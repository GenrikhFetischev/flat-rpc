import { readFileSync } from "node:fs";

export function packageChannel(version) {
  return version.includes("-") ? "next" : "latest";
}

export function releaseChannel(tag, prerelease, version) {
  if (tag !== "v" + version || prerelease !== version.includes("-")) {
    throw Error("Release tag and prerelease status must match package version " + version);
  }
  return packageChannel(version);
}

if (import.meta.main) {
  const { version } = JSON.parse(readFileSync("packages/flat-rpc/package.json"));
  if (process.argv[2] === "--package-channel") {
    console.log(packageChannel(version));
  } else {
    const { release } = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH));
    console.log(releaseChannel(release.tag_name, release.prerelease, version));
  }
}
