<script setup>
import { computed, onMounted, ref } from "vue";
import { useData } from "vitepress";

const { page, frontmatter } = useData();
const width = ref("standard");
const widthKey = "flat-rpc:reading-width";
onMounted(() => {
  try {
    const saved = localStorage.getItem(widthKey);
    if (["compact", "standard", "wide"].includes(saved)) width.value = saved;
  } catch {
    // Storage can be disabled in private browsing.
  }
});

function changeWidth(event) {
  width.value = event.target.value;
  try {
    localStorage.setItem(widthKey, width.value);
  } catch {
    // The chosen width still works for this page.
  }
}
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
const versions = {
  "0.1.0-beta.1": beta,
  "0.2.0-alpha.3": { alpha: "First call" },
  Next: upcoming,
};
const version = computed(() =>
  Object.keys(versions).find(name => Object.hasOwn(versions[name], current.value)) ?? "0.1.0-beta.1",
);
const pages = computed(() => versions[version.value]);
const position = computed(() =>
  Object.keys(pages.value).indexOf(current.value),
);
const following = computed(
  () => Object.keys(beta)[position.value + 1] ?? "index",
);

function switchVersion(event) {
  const [first] = Object.keys(versions[event.target.value]);
  location.href = first + ".html";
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
      <label class="reading-width">
        Width
        <select aria-label="Reading width" :value="width" @change="changeWidth">
          <option value="compact">Compact</option>
          <option value="standard">Standard</option>
          <option value="wide">Full width</option>
        </select>
      </label>
      <select
        aria-label="Version"
        :value="version"
        @change="switchVersion"
      >
        <option v-for="(_, name) in versions" :key="name">{{ name }}</option>
      </select>
      <a href="https://github.com/GenrikhFetischev/flat-rpc">GitHub ↗</a>
    </div>
  </header>
  <div class="layout" :data-width="width">
    <nav aria-label="Documentation">
      <small>Documentation</small>
      <a
        v-for="(label, id) in pages"
        :key="id"
        :href="id + '.html'"
        :aria-current="id === current ? 'page' : undefined"
        >{{ label }}</a
      >
      <template v-if="pages === beta">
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
      <h1>{{ frontmatter.title }}</h1>
      <Content />
      <footer v-if="pages === beta">
        <a :href="following + '.html'">{{ beta[following] }} →</a>
      </footer>
    </main>
  </div>
</template>
