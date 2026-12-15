---
title: Image Cache It
description: An image view that downloads, caches and post-processes remote images.
---

# Image Cache It

<PluginHeader />

An image view with a disk and memory cache. On iOS it is built on [SDWebImage](https://github.com/SDWebImage/SDWebImage) 5.21.2 (added through Swift Package Manager), and on Android on [Glide](https://github.com/bumptech/glide) 5.0.5 with the OkHttp integration. It supports request headers, placeholder, error and fallback images, CSS-like image filters, and colour overlays. Static helpers let you prefetch and query the cache without a view.

## Installation

```bash
npm install @triniwiz/nativescript-image-cache-it
```

No manual setup is required. On iOS, the SDWebImage Swift package is declared in the plugin's `nativescript.config.ts`. On Android, the Glide, OkHttp and transformation libraries are pulled from Maven Central and JitPack.

## Usage

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:ui="@triniwiz/nativescript-image-cache-it">
  <StackLayout>
    <ui:ImageCacheIt src="https://picsum.photos/id/237/600/400"
                     width="300" height="200"
                     stretch="aspectFill"
                     placeHolder="res://placeholder"
                     errorHolder="res://broken"
                     fallback="~/assets/fallback.png"
                     headers="{{ headers }}"
                     loadEnd="{{ onLoadEnd }}"
                     error="{{ onError }}" />

    <ui:ImageCacheIt src="https://picsum.photos/id/238/600/400"
                     height="200"
                     style="filter: blur(4) grayscale(100%); overlay-color: rgba(0, 0, 0, 0.4);" />
  </StackLayout>
</Page>
```

```ts
import { EventData, Observable } from '@nativescript/core';

export class GalleryViewModel extends Observable {
  headers = new Map<string, string>([['Authorization', 'Bearer my-token']]);

  onLoadEnd(args: EventData) {
    console.log('loaded');
  }

  onError(args: EventData & { message?: string; error?: string }) {
    console.log('failed', args.message ?? args.error);
  }
}
```

`filter`, `overlay-color` and `tint-color` are CSS properties. Set them in a stylesheet or an inline `style`.

### Cache helpers

```ts
import { ImageCacheIt } from '@triniwiz/nativescript-image-cache-it';

ImageCacheIt.maxDiskCacheSize = 200 * 1024 * 1024;

const url = 'https://picsum.photos/id/237/600/400';
const cachedPath = await ImageCacheIt.getItem(url);

try {
  await ImageCacheIt.hasItem(url);
  console.log('cached at', cachedPath);
} catch {
  console.log('not cached');
}

await ImageCacheIt.clear();
```

### Frameworks

::: code-group

```ts [Angular]
import { NgModule } from '@angular/core';
import { ImageCacheItModule } from '@triniwiz/nativescript-image-cache-it/angular';

@NgModule({
  imports: [ImageCacheItModule],
})
export class GalleryModule {}
```

```html [Angular template]
<ImageCacheIt [src]="url" height="200" stretch="aspectFill" placeHolder="res://placeholder" (loadEnd)="onLoadEnd($event)"></ImageCacheIt>
```

```ts [Vue 2]
import Vue from 'nativescript-vue';
import ImageCacheIt from '@triniwiz/nativescript-image-cache-it/vue';

Vue.use(ImageCacheIt);
```

```html [Vue 2 template]
<ImageCacheIt :src="url" height="200" stretch="aspectFill" placeHolder="res://placeholder" @loadEnd="onLoadEnd" />
```

:::

The Vue binding is a NativeScript-Vue 2 plugin (`Vue.registerElement('ImageCacheIt', ...)`). On NativeScript-Vue 3, register `ImageCacheIt` from `@triniwiz/nativescript-image-cache-it` yourself, see [Registering a view yourself](/guide/frameworks#registering-a-view-yourself). React and Svelte can register it the same way.

## API

### ImageCacheIt

Extends `View`. CSS type name: `ImageCacheIt`.

#### Properties

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `src` | `string \| ImageSource \| ImageAsset` | — | Image to show: an `http(s)` URL, a `~/` app path, a file path or `res://` resource. |
| `imageSource` | `ImageSource` | — | Set the displayed image directly. |
| `stretch` | `'none' \| 'aspectFill' \| 'aspectFit' \| 'fill'` | `'aspectFit'` | Scaling mode. |
| `placeHolder` | `string \| ImageSource` | — | Shown while loading. A `res://` resource, a `~/` path or an `ImageSource`. |
| `errorHolder` | `string \| ImageSource` | — | Shown when loading fails. |
| `fallback` | `string \| ImageSource` | — | Shown when `src` is empty or fails. On iOS, strings are loaded with `ImageSource.fromFileOrResourceSync`. |
| `headers` | `Map<string, string>` | — | HTTP headers sent with the request. |
| `priority` | `Priority` | `Priority.Normal` | Download priority. |
| `loadMode` | `'sync' \| 'async'` | `'async'` | Load mode for local images. iOS only. |
| `decodeWidth` | `number` | — | Downsample the decoded bitmap to this width, in pixels. Android only resizes when both sizes are set. On iOS it only applies to remote images. |
| `decodeHeight` | `number` | — | Downsample the decoded bitmap to this height, in pixels. |
| `transition` | `Transition` | `Transition.None` | `Transition.Fade` fades in images that weren't served from the memory cache. iOS only. |
| `isLoading` | `boolean` | `false` | Declared. Only updated by the shared `ImageSource` loading path. |
| `progress` | `number` | `0` | Declared. Use the `progress` event for download progress. |

#### CSS properties

| CSS property | View property | Description |
| --- | --- | --- |
| `filter` | `filter` | Space-separated filter functions: `blur()`, `brightness()`, `contrast()`, `grayscale()` / `greyscale()`, `hue()`, `invert()`, `opacity()`, `saturate()` and `sepia()`. Arguments accept numbers, `%`, `px` or `dip` where applicable. |
| `overlay-color` | `overLayColor` (style) | Colour composited over the image. |
| `tint-color` | `tintColor` | Tint applied to the image, useful for template icons. |

#### Static members

| Member | Type | Description |
| --- | --- | --- |
| `getItem(src: string, headers?: Map<string, string>)` | `Promise<string>` | Download `src` into the cache (if needed) and resolve with the cached file path. |
| `hasItem(src: string)` | `Promise<void>` | Resolves if `src` is cached and rejects if it isn't. |
| `deleteItem(src: string)` | `Promise<void>` | Remove `src` from the disk cache. On Android this also clears the memory cache, because Glide can't evict a single entry from it. |
| `clear()` | `Promise<void>` | Clear the memory and disk caches. |
| `enableAutoMM()` | `void` | Clear the memory cache when the system reports low memory. |
| `disableAutoMM()` | `void` | Stop automatic memory management. |
| `maxDiskCacheSize` | `number` | Disk cache size in bytes. |
| `maxMemoryCacheSize` | `number` | Memory cache size. On iOS this is SDWebImage's `maxMemoryCost`. |
| `maxDiskCacheAge` | `number` | Maximum age of disk entries, in seconds. iOS only. On Android the value is stored but never applied. |

On Android, the cache sizes take effect when Glide initializes, so set them before the first image loads.

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `loadStart` | iOS: `src`. Android: `url` | A load began. |
| `progress` | iOS: `current`, `total`, `progress`, `src`. Android: `loaded`, `total`, `progress`, `url` | Download progress. |
| `loadEnd` | iOS: `src`, `image`. Android: `url`, `image` | The image finished loading. |
| `error` | iOS: `src`, `error`. Android: `message`, `url` | Loading failed. |

The static event-name fields are `ImageCacheIt.onLoadStartEvent`, `onProgressEvent`, `onLoadEndEvent` and `onErrorEvent`.

### Priority

| Member | Value |
| --- | --- |
| `Priority.Low` | `0` |
| `Priority.Normal` | `1` |
| `Priority.High` | `2` |

### Transition

| Member | Value |
| --- | --- |
| `Transition.Fade` | `'fade'` |
| `Transition.None` | `'none'` |

### ImageCacheItError

Promise rejections from the static helpers are `ImageCacheItError` instances. `message` holds the native description and `native` the underlying `NSError` or `java.lang.Exception`.

## Platform notes

- Event payload field names differ between platforms (see the events table). If you share handlers, read both names.
- On Android, `deleteItem` removes the original download from Glide's disk cache. Resized or transformed copies that Glide cached separately stay until they expire or `clear()` is called.
