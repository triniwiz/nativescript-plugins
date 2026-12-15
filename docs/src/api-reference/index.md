---
title: All plugins
aside: false
---

# All plugins

Every package is published to npm under the `@triniwiz` scope and follows the same install flow: `npm install` the package, then rebuild your app. See [Getting started](/guide/getting-started) for details.

<PluginGrid />

::: tip Looking for Supabase?
The Supabase plugins have moved to the NativeScript organization: [`@nativescript/supabase`](https://github.com/NativeScript/supabase).
:::

## In development

These packages live in the [repository](https://github.com/triniwiz/nativescript-plugins/tree/main/packages) but have not been released to npm yet. Their APIs may change.

<script setup>
import { inDevelopment } from '../.vitepress/plugins'
</script>

<ul>
  <li v-for="p in inDevelopment" :key="p.pkg"><strong>{{ p.name }}</strong>: <code>{{ p.pkg }}</code></li>
</ul>
