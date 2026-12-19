<script setup>
import { computed } from "vue";
import { useData } from "vitepress";

const { page, frontmatter } = useData();
const beta = {
  index: "Overview",
  tutorial: "Your first call",
  extend: "Add a method",
  browser: "Browser & WebSocket",
  reference: "Reference",
};
const current = computed(() => page.value.relativePath.replace(/\.md$/, ""));
const upcoming = {
  next: "First calls",
  hosts: "JavaScript hosts",
  operations: "API & operations",
  playground: "Playground",
};
const next = computed(() => Object.hasOwn(upcoming, current.value));
const pages = computed(() => next.value ? upcoming : beta);
const position = computed(() =>
  Object.keys(pages.value).indexOf(current.value),
);
const following = computed(
  () => Object.keys(beta)[position.value + 1] ?? "index",
);

function switchVersion(event) {
  location.href = event.target.value === "Next" ? "next.html" : "index.html";
}

async function copy({ target }) {
  if (!target.matches("figure button")) return;
  const code = target.closest("figure").querySelector("code");
  try {
    await navigator.clipboard.writeText(code.textContent);
    target.textContent = "Copied";
  } catch {
    window.getSelection().selectAllChildren(code);
    target.textContent = "Selected";
  }
  setTimeout(() => {
    target.textContent = "Copy";
  }, 1800);
}
</script>

<template>
  <header>
    <div>
      <a class="brand" href="index.html">
        <svg width="32" height="32" viewBox="0 0 32 32" aria-hidden="true">
          <path
            fill="#f65a26"
            d="M1 9 16 1l15 8-15 8zM1 16l4-2 11 6 11-6 4 2-15 8zM1 23l4-2 11 6 11-6 4 2-15 8z"
          /></svg
        >flat-rpc
      </a>
      <select
        aria-label="Version"
        :value="next ? 'Next' : '0.1.0-beta.1'"
        @change="switchVersion"
      >
        <option>0.1.0-beta.1</option>
        <option>Next</option>
      </select>
      <a href="https://github.com/GenrikhFetischev/flat-rpc">GitHub ↗</a>
    </div>
  </header>
  <div class="layout">
    <nav aria-label="Documentation">
      <small>Documentation</small>
      <a
        v-for="(label, id) in pages"
        :key="id"
        :href="id + '.html'"
        :aria-current="id === current ? 'page' : undefined"
        >{{ label }}</a
      >
      <template v-if="!next">
        <small>Packages</small>
        <a
          href="https://github.com/GenrikhFetischev/flat-rpc/releases/tag/v0.1.0-beta.1"
          >v0.1.0-beta.1 ↗</a
        >
        <a href="https://crates.io/crates/flat-rpc">crates.io ↗</a>
        <a href="https://www.npmjs.com/package/flat-rpc">npm ↗</a>
      </template>
    </nav>
    <main v-if="page.isNotFound"><h1>Page not found</h1></main>
    <main v-else @click="copy">
      <small>0{{ position + 1 }} &nbsp; / &nbsp; {{ pages[current] }}</small>
      <h1>{{ frontmatter.title }}</h1>
      <Content />
      <footer v-if="!next">
        <a :href="following + '.html'">{{ beta[following] }} →</a>
      </footer>
    </main>
  </div>
</template>
