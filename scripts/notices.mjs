import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

// Include build, development and target-specific packages for review.
// A file name match alone never means that redistribution is cleared.
export function inventory(packages, list) {
  return packages.filter(p => p.source).map(p => {
    const dir = dirname(p.manifest_path);
    const files = list(dir).filter(name => /^(licen[cs]e|copying|notice|authors|third.party)/i.test(name)).sort();
    return { name: p.name, version: p.version, license: p.license, repository: p.repository,
      dir, files, missing: !files.some(name => /^(licen[cs]e|copying)/i.test(name)) };
  });
}

if (import.meta.main) {
  const { packages } = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--format-version", "1"],
    { encoding: "utf8", maxBuffer: 16 << 20 }));
  const rows = inventory(packages, dir => readdirSync(dir, {withFileTypes: true})
    .filter(entry => entry.isFile()).map(entry => entry.name));
  rows.sort((a, b) => Buffer.compare(Buffer.from(a.name + "@" + a.version), Buffer.from(b.name + "@" + b.version)));
  const sections = [];
  for (const row of rows) {
    const title = row.name + " " + row.version;
    sections.push(title + " | " + (row.license ?? "UNKNOWN") + " | " + (row.repository ?? ""));
    if (row.missing || !row.license) {
      console.warn("Review upstream license for", title);
      sections.push("REVIEW REQUIRED");
    }
    for (const file of row.files) {
      sections.push(title + "/" + file, readFileSync(join(row.dir, file), "utf8"));
    }
  }
  mkdirSync("target", {recursive: true});
  writeFileSync("target/rust-notices.txt", sections.join("\n\n"));
  console.log(rows.length, "external Cargo packages reviewed by filename. See target/rust-notices.txt");
}
