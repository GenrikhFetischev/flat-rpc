import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const flatcCommit = "2dd7856f43061de02fae4f41470149fe108dd1b8";

// Include build tools, dev dependencies and all targets in the release workspace.
export function inventory(cargo, npm) {
  const components = new Map();
  function add(name, version, purl, license, type = "library") {
    components.set(purl, { name, version, purl, type, "bom-ref": purl,
      licenses: [{ license: { name: license ?? "NOASSERTION" } }] });
  }
  for (const { name, version, source, license } of cargo) {
    if (source) add(name, version, "pkg:cargo/" + name + "@" + version, license);
  }
  for (const [path, pkg] of Object.entries(npm)) {
    if (!path.includes("node_modules/") || pkg.link) continue;
    const name = pkg.name ?? path.split("node_modules/").at(-1);
    add(name, pkg.version, "pkg:npm/" + name.replace("@", "%40") + "@" + pkg.version, pkg.license);
  }
  add("flatc", "26.12.11", "pkg:github/google/flatbuffers@v26.12.11", "Apache-2.0", "application");
  return { bomFormat: "CycloneDX", specVersion: "1.5", version: 1, components: [...components.values()] };
}

export async function scan(components, request = fetch) {
  const queries = components.map(({ purl }) => purl.startsWith("pkg:github/")
    ? { commit: flatcCommit } : { package: { purl } });
  const response = await request("https://api.osv.dev/v1/querybatch", {
    method: "POST", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ queries }), signal: AbortSignal.timeout(60000),
  });
  if (!response.ok) throw Error("OSV HTTP " + response.status);
  const { results } = await response.json();
  if (!Array.isArray(results) || results.length !== queries.length) throw Error("Incomplete OSV batch");
  return results.flatMap((result, index) => {
    if (!result || typeof result !== "object" || Array.isArray(result) ||
        Object.keys(result).some(k => k !== "vulns") ||
        ("vulns" in result && !Array.isArray(result.vulns))) {
      throw Error("Incomplete OSV response for " + components[index].purl);
    }
    return (result.vulns ?? []).map(({ id }) => {
      if (!id) throw Error("Incomplete OSV finding");
      return { purl: components[index].purl, id };
    });
  });
}

if (import.meta.main) {
  const cargo = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--format-version", "1"],
    { maxBuffer: 16 << 20 }));
  const npm = JSON.parse(readFileSync("package-lock.json"));
  const bom = inventory(cargo.packages, npm.packages);
  mkdirSync("target/evidence", { recursive: true });
  const write = (file, data) => writeFileSync("target/evidence/" + file, JSON.stringify(data, null, 2) + "\n");
  write("sbom.cdx.json", bom);
  const findings = await scan(bom.components);
  const scanned = bom.components.length;
  write("osv.json", { scanned, flatcCommit, timestamp: new Date().toISOString(), findings });
  console.log("OSV scanned", scanned, "components");
  for (const { purl, id } of findings) console.warn("Review required", purl, "https://osv.dev/vulnerability/" + id);
}
