# Documentation site

Run `node website/build.mjs` from the repository root. Open `target/pages/index.html` in a browser. The generator embeds the Notes schema, build script and Rust handler from the checkout. The client and manifest in tutorial/ target the published beta.

Run `sh examples/notes/check.sh --browser` once to install the example's Playwright and pinned Chromium. Then `node website/test.mjs` rebuilds and checks links, page width, navigation and copy controls.

To publish from a reviewed, clean checkout, run `sh website/publish.sh`. This tests the site and pushes a new commit containing only the listed static files to gh-pages. GitHub serves the branch root at https://genrikhfetischev.github.io/flat-rpc/. Merging source changes alone does not deploy. Keep version links, install commands and dependency pins aligned when changing releases.
