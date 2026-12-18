# Documentation site

Use the repository's Node version, npm, stable Rust, Git and curl. From this directory run

```sh
npm ci --ignore-scripts
npx playwright install --only-shell chromium
npm test
```

The test builds VitePress and serves the production output at the Pages base path. Chromium checks the original five HTML URLs and Next, internal links, navigation, version switching, layout and copy controls. The test executes shell commands from the rendered tutorials in a temporary directory, including installing the published CLI and cloning the tagged browser example. Run only on trusted code or in an isolated CI runner. Internet access is required.

For editing, run `npx vitepress dev docs`. Keep the published beta snippets self-contained and put unreleased changes in `docs/next.md`. The custom theme preserves the original layout. The site pins VitePress 2 alpha to use Vite 8 independently of the runtime packages.

## Publishing

Set GitHub Pages to GitHub Actions and allow main in the github-pages deployment environment. Protect main with required review. The Documentation workflow checks every PR. Pushes to main and manual runs on main deploy the tested output to [Pages](https://genrikhfetischev.github.io/flat-rpc/). Only the separate deployment job has Pages write and OIDC permissions.
