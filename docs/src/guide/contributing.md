# Contributing

All plugins live in a single Nx workspace: [triniwiz/nativescript-plugins](https://github.com/triniwiz/nativescript-plugins).

```bash
git clone https://github.com/triniwiz/nativescript-plugins.git
cd nativescript-plugins
npm run setup
npm start
```

`npm start` opens an interactive menu to build packages, run the demo apps and focus the workspace on a single package.

## Layout

| Path | Contents |
| --- | --- |
| `packages/<name>` | Plugin source. Shared code goes in `common.ts`, platform code in `index.ios.ts` / `index.android.ts` |
| `tools/demo/<name>` | Demo code shared by every demo flavor |
| `apps/demo` | Plain NativeScript demo app |
| `apps/demo-angular` | Angular demo app |
| `docs` | This site (VitePress) |

## Useful commands

| Command | Description |
| --- | --- |
| `npm run add` | Scaffold a new package and wire it into the demos |
| `npm run add-angular` | Add an Angular entry point to a package |
| `npm run publish-packages` | Build and publish one or more packages |
| `npm run docs:dev` | Run this documentation site locally |
| `npm run docs:build` | Build the documentation site |

## Docs

Plugin pages live in `docs/src/api-reference/<slug>.md`. The plugin list, categories and badges come from `docs/src/.vitepress/plugins.ts`, so add a new package there and the sidebar and the plugin index pick it up.
