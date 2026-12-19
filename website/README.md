# Documentation site

Use the repository's Node version, npm, stable Rust, Git and curl. From this directory run

```sh
git fetch origin main:refs/remotes/origin/main tag v0.1.0-beta.1
npm ci --ignore-scripts
npx playwright install --only-shell chromium
npm test
```

The test builds VitePress and serves the production output at the Pages base path. Chromium checks the original five HTML URLs and Next, internal links, navigation, version switching, layout and copy controls. Git checks repository links against the fetched main branch and beta tag. Package links must match the two registry URLs. The test executes shell commands from the rendered tutorials in a temporary directory, including installing the published CLI and cloning the tagged browser example. Run only on trusted code or in an isolated CI runner. Internet access is required.

For editing, run `npx vitepress dev docs`. Keep the published beta snippets self-contained and put unreleased changes in the Next pages. The custom theme preserves the original layout. The site pins VitePress 2 alpha to use Vite 8 independently of the runtime packages.

On desktop, use the header’s Width menu to choose Compact, Standard or Full width. The site remembers this choice in the browser across versions. Small screens use the available width automatically.

The version selector separates the published beta, the [alpha.2 registry quickstart](docs/alpha.md) and Next. The site test installs both published CLIs into temporary directories and runs the examples from the rendered pages.

## Next tutorials

The package and interoperability jobs execute the labeled code blocks from [First calls](docs/next.md) and [JavaScript hosts](docs/hosts.md). Keep each label unique within its page. From the repository root, build the CLI, run `target/debug/flat-rpc flatc` and `npm ci --ignore-scripts`, then run `sh scripts/rehearse.sh` to test the four pairings. Follow the [packed interoperability setup](../docs/interop.md) to run `node website/hosts.mjs` with the delivery tarball, Bun and Deno. Both checks use temporary consumer projects.

VitePress highlights code at build time. The theme uses file extensions and the TypeScript label to identify source examples. Command blocks default to shell syntax. Keep expected output as plain text. The playground imports its source files through VitePress snippets so the highlighted code works offline.

## First-call trial

For [#99](https://github.com/GenrikhFetischev/flat-rpc/issues/99), ask a developer new to flat-rpc to follow First calls on a supported environment. Prepare the prerequisites and build the checkout first. Start timing when the developer begins project initialization. Include retries and troubleshooting. Stop at the first successful `hello` and compare the elapsed time with five minutes.

Record the revision, OS and architecture, tool versions, cache state, caller and responder, commands attempted, elapsed time and any points of confusion or assistance in the issue. If the developer stops early, record where they stopped and why.

## Publishing

Set GitHub Pages to GitHub Actions and allow main in the github-pages deployment environment. Protect main with required review. The Documentation workflow checks every PR. Pushes to main and manual runs on main deploy the tested output to [Pages](https://genrikhfetischev.github.io/flat-rpc/). After acquiring the deployment lock, the workflow skips superseded commits. Only the separate deployment job has Pages write and OIDC permissions.

## Next playground

The playground bundles the repository runtime and checked-in Notes bindings. The browser only parses JSON input. To refresh the bindings from the repository root, run

```sh
cargo run --locked -- generate examples/notes/schema.fbs --js website/playground/generated --js-role both
```

Append `--check` to verify freshness without writing. Chromium switches offline after loading the page to exercise the in-memory calls.
