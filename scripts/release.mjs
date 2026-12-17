import { readFileSync } from "node:fs";

export function releaseChannel(tag, prerelease, version) {
  if (tag !== "v" + version || prerelease !== version.includes("-")) {
    throw Error("Release tag and prerelease status must match package version " + version);
  }
  return prerelease ? "next" : "latest";
}

if (import.meta.main) {
  const { release } = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH));
  const { version } = JSON.parse(readFileSync("packages/flat-rpc/package.json"));
  console.log(releaseChannel(release.tag_name, release.prerelease, version));
}
