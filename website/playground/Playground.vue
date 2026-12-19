<script setup>
import { ref, watch, onMounted } from "vue";
import { decode } from "flat-rpc/wire";
import { call, delayMs, timeoutMs } from "./call.js";
import schema from "../../examples/notes/schema.fbs?raw";
import implementation from "./call.js?raw";
import caller from "./generated/rpc-client.js?raw";
import responder from "./generated/rpc-server.js?raw";

const sources = {
  "schema.fbs": schema,
  "call.js": implementation,
  "rpc-client.js": caller,
  "rpc-server.js": responder,
};
const file = ref("schema.fbs");
const input = ref('{\n  "key": "welcome"\n}');
const method = ref("get");
const outcome = ref("success");
const busy = ref(false);
const result = ref("");
const frames = ref([]);
const title = ref("Result");
function reset() {
  result.value = "";
  frames.value = [];
  title.value = "Result";
}
watch([input, method, outcome], reset);
function inspect(bytes, value) {
  const { kind, body } = decode(bytes);
  return {
    kind,
    total: bytes.length,
    payload: body.length,
    json: value && new TextEncoder().encode(JSON.stringify(value)).length,
    hex: Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join(" "),
  };
}
async function run() {
  reset();
  let request;
  try {
    request = JSON.parse(input.value);
    if (typeof request?.key !== "string" || Object.keys(request).length !== 1)
      throw new TypeError();
  } catch {
    title.value = "Invalid request";
    result.value =
      'Enter a JSON object with one string field, such as {"key":"welcome"}.';
    return;
  }
  busy.value = true;
  try {
    const trace = await call(method.value, request, outcome.value);
    frames.value = trace.frames.map((bytes, i) =>
      inspect(bytes, i ? trace.result : request),
    );
    if (trace.error?.code === "Timeout") {
      title.value = "Timeout";
      result.value =
        `The caller stopped waiting after ${timeoutMs} ms. The responder waits ${delayMs} ms. No reply was received.`;
    } else if (trace.error) {
      title.value = trace.error.code + " error";
      result.value = [trace.error.remoteCode, trace.error.message]
        .filter(Boolean)
        .join(" · ");
    } else {
      result.value = JSON.stringify(trace.result, null, 2);
    }
  } catch (error) {
    title.value = "Call failed";
    result.value = error.message;
  } finally {
    busy.value = false;
  }
}
onMounted(run);
</script>

<template>
  <form @submit.prevent="run">
    <fieldset :disabled="busy">
      <label
        >Method<select v-model="method">
          <option value="get">Notes.Get</option>
          <option value="exists">Notes.Exists</option>
        </select></label
      >
      <label
        >Outcome<select v-model="outcome">
          <option value="success">Success</option>
          <option value="error">Application error</option>
          <option value="timeout">Timeout</option>
        </select></label
      >
      <label
        >Request JSON<textarea
          v-model="input"
          maxlength="1024"
          spellcheck="false"
          rows="5"
        ></textarea>
      </label>
      <button>{{ busy ? "Running…" : "Run call" }}</button>
      <div role="status" aria-atomic="true">
        <span>{{ title }}</span>
        <pre>{{
          result || (busy ? "Waiting…" : "Run to inspect the reply.")
        }}</pre>
      </div>
    </fieldset>
  </form>
  <section v-if="frames.length">
    <h2>Wire frames</h2>
    <p>
      Compare the complete frame with its FlatBuffers payload and the same data
      as compact UTF-8 JSON.
    </p>
    <figure
      v-for="frame in frames"
      :key="frame.kind"
      :aria-label="frame.kind === 'request' ? 'Request frame' : 'Reply frame'"
    >
      <figcaption>
        {{ frame.kind }} · {{ frame.total }} B
        <span
          >{{ frame.payload }} B payload
          <template v-if="frame.json">
            · {{ frame.json }} B JSON</template
          ></span
        >
      </figcaption>
      <pre>{{ frame.hex }}</pre>
    </figure>
  </section>
  <details>
    <summary>Inspect source</summary>
    <label
      >Source file<select v-model="file">
        <option v-for="(_, name) in sources" :key="name">{{ name }}</option>
      </select></label
    >
    <figure>
      <figcaption>
        {{ file }}<button type="button" aria-live="polite">Copy</button>
      </figcaption>
      <pre tabindex="0"><code>{{ sources[file] }}</code></pre>
    </figure>
  </details>
</template>

<style scoped>
form,
details {
  background: white;
  border: 1px solid var(--line);
  border-radius: 12px;
  padding: 20px;
  margin-top: 24px;
}
fieldset {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  align-items: end;
  gap: 16px;
  border: none;
  margin: 0;
  padding: 0;
  min-width: 0;
}
label,
[role="status"] {
  display: grid;
  gap: 7px;
  font-size: 14px;
  font-weight: 650;
  min-width: 0;
}
select,
textarea,
[role="status"] pre {
  color: inherit;
  border: 1px solid #c7cdd5;
  border-radius: 7px;
  padding: 10px;
  font:
    14px/1.6 ui-monospace,
    monospace;
  width: 100%;
  min-width: 0;
  background: #fff;
}
select,
form button {
  height: 44px;
}
form button {
  grid-row: 3;
  color: white;
  background: #a93610;
  font-size: 15px;
  font-weight: 650;
  border: none;
  padding-inline: 20px;
}
form button:hover {
  background: #822508;
}
textarea {
  resize: vertical;
}
[role="status"] {
  grid-column: 2/-1;
  grid-row: 2;
  align-self: stretch;
  grid-template-rows: auto 1fr;
}
[role="status"] pre {
  background: #eef5eb;
  border-color: #d6e2d2;
}
pre {
  white-space: pre-wrap;
  max-height: 320px;
  overflow-wrap: anywhere;
}
figure {
  margin: 14px 0;
}
figcaption {
  flex-wrap: wrap;
  gap: 6px;
  text-transform: capitalize;
}
figcaption span {
  text-transform: none;
  color: var(--muted);
}
section p {
  font-size: 15px;
}
details label {
  margin-top: 14px;
}
details pre {
  white-space: pre;
}
@media (max-width: 950px) {
  fieldset {
    grid-template-columns: 1fr;
  }
  [role="status"] {
    grid-column: auto;
    grid-row: auto;
  }
  form,
  details {
    padding: 14px;
  }
  form button {
    grid-row: 4;
  }
}
</style>
