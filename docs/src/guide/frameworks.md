# Using with frameworks

Every plugin works in plain NativeScript (TypeScript/JavaScript with XML). View plugins also ship bindings for the popular flavors. The badges at the top of each plugin page show which flavors are supported.

Non-visual plugins (Socket.IO, Couchbase, Stripe APIs, WebRTC APIs, …) are plain classes and functions, so you import and use them the same way in every flavor.

## Angular

Packages with Angular support ship a secondary `angular` entry point that exports an `NgModule` registering the elements:

```ts
import { NgModule, NO_ERRORS_SCHEMA } from '@angular/core';
import { PagerModule } from '@triniwiz/nativescript-pager/angular';

@NgModule({
  imports: [PagerModule],
  schemas: [NO_ERRORS_SCHEMA],
})
export class FeatureModule {}
```

For standalone components, add the module to the component's `imports`.

## Vue

Packages with Vue support ship a `vue` entry point written for NativeScript-Vue 2:

```ts
import Vue from 'nativescript-vue';
import PagerPlugin from '@triniwiz/nativescript-pager/vue';

Vue.use(PagerPlugin);
```

On NativeScript-Vue 3, register the view directly with `registerElement` (see [below](#registering-a-view-yourself)). The element names each plugin registers (for example `<Pager>` vs `<NativePager>`) are listed on its page.

## React and Svelte

Packages with React or Svelte support ship `react` / `svelte` entry points with a registration helper. Call it once before the app starts and use the element in JSX or Svelte markup. The exact helper is documented on each plugin page.

## Registering a view yourself

If a plugin doesn't ship bindings for your flavor, you can still register its view manually:

::: code-group

```ts [Angular]
import { registerElement } from '@nativescript/angular';
registerElement('StarRating', () => require('@triniwiz/nativescript-star-ratings').StarRating);
```

```ts [Vue]
import { registerElement } from 'nativescript-vue';
registerElement('StarRating', () => require('@triniwiz/nativescript-star-ratings').StarRating);
```

```ts [React]
import { registerElement } from 'react-nativescript';
registerElement('starRating', () => require('@triniwiz/nativescript-star-ratings').StarRating);
```

```ts [Svelte]
import { registerNativeViewElement } from 'svelte-native/dom';
registerNativeViewElement('starRating', () => require('@triniwiz/nativescript-star-ratings').StarRating);
```

:::
