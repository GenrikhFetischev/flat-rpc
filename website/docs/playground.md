---
title: RPC playground
---

<script setup>
import Playground from "../playground/Playground.vue"
</script>

Edit a Notes request and trace the call. The JavaScript responder runs in memory in this tab. No request leaves your browser.

<Playground>
  <template #schema>

<<< ../../examples/notes/schema.fbs

  </template>
  <template #implementation>

<<< ../playground/call.js

  </template>
  <template #caller>

<<< ../playground/generated/rpc-client.js

  </template>
  <template #responder>

<<< ../playground/generated/rpc-server.js

  </template>
</Playground>
