import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";

export function notesChecks(event, ref) {
  const core = ["examples/notes/check.sh"];
  const browser = [...core, "--browser"];
  const perf = ["examples/notes/perf/check.sh"];
  if (event === "pull_request") return [core];
  if (event === "push" && ref === "refs/heads/main") return [browser];
  // Reusable workflows see the caller's event.
  if (event === "schedule" || event === "release") return [browser, perf];
  throw new Error(`Unsupported CI trigger: ${event} ${ref}`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv[2] === "gate") {
    const jobs = JSON.parse(process.env.JOBS);
    const required = new Set(["notes", "typescript", "packages", "native", "delivery", "interop", "compilers", ...Object.keys(jobs)]);
    for (const job of required) {
      const result = jobs[job]?.result;
      if (result !== "success") throw new Error(`${job}: ${result ?? "missing"}`);
    }
  } else {
    for (const args of notesChecks(process.env.GITHUB_EVENT_NAME, process.env.GITHUB_REF)) {
      execFileSync("sh", args, { stdio: "inherit" });
    }
  }
}
