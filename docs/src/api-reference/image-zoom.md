---
title: Image Zoom
description: An image view with pinch-to-zoom and panning.
---

# Image Zoom

<PluginHeader />

An image view you can pinch-zoom and pan. On iOS it is a `UIImageView` inside a zooming `UIScrollView`. On Android it is [ZoomLayout](https://github.com/natario1/ZoomLayout)'s `ZoomImageView` (1.9.0), with images loaded through Glide 5.0.5.

## Installation

```bash
npm install @triniwiz/nativescript-image-zoom
```

No platform setup is required.

## Usage

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:ui="@triniwiz/nativescript-image-zoom">
  <GridLayout>
    <ui:ImageZoom src="~/assets/photo.jpg"
                  stretch="aspectFit"
                  minZoom="1"
                  maxZoom="5" />
  </GridLayout>
</Page>
```

```ts
import { ImageSource, Page } from '@nativescript/core';
import { ImageZoom } from '@triniwiz/nativescript-image-zoom';

export function showRemote(page: Page) {
  const zoom = page.getViewById<ImageZoom>('image');
  zoom.src = 'https://picsum.photos/id/1018/1600/1200';
}

export function showImageSource(page: Page, source: ImageSource) {
  page.getViewById<ImageZoom>('image').src = source as any;
}
```

### Frameworks

The package doesn't ship framework bindings. Register the view yourself, see [Registering a view yourself](/guide/frameworks#registering-a-view-yourself):

::: code-group

```ts [Angular]
import { registerElement } from '@nativescript/angular';
import { ImageZoom } from '@triniwiz/nativescript-image-zoom';

registerElement('ImageZoom', () => ImageZoom);
```

```ts [Vue]
import { registerElement } from 'nativescript-vue';
import { ImageZoom } from '@triniwiz/nativescript-image-zoom';

registerElement('ImageZoom', () => ImageZoom);
```

```ts [React]
import { registerElement } from 'react-nativescript';
import { ImageZoom } from '@triniwiz/nativescript-image-zoom';

registerElement('imageZoom', () => ImageZoom);
```

```ts [Svelte]
import { registerNativeViewElement } from 'svelte-native/dom';
import { ImageZoom } from '@triniwiz/nativescript-image-zoom';

registerNativeViewElement('imageZoom', () => ImageZoom);
```

:::

## API

### ImageZoom

Extends `View`.

#### Properties

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `src` | `string \| ImageSource \| ImageAsset` | — | Image to show. Accepts `http(s)` URLs, `~/` app paths, absolute file paths, `res://` resources, `ImageSource` and `ImageAsset`. |
| `minZoom` | `number` | `1` | Minimum zoom factor. |
| `maxZoom` | `number` | `4` | Maximum zoom factor. |
| `zoomScale` | `number` | `1` | Zoom factor to apply. |
| `stretch` | `'none' \| 'aspectFill' \| 'aspectFit' \| 'fill'` | `'aspectFit'` | Scaling mode. See platform notes. |
| `resize` | `string` | — | `"width,height"` in pixels: Glide downsamples the image to this size before display. Android only. |

On Android, `borderRadius`, the per-corner radius properties and the border widths are applied to the image itself as rounded-corner transformations.

## Platform notes

- **Android:** `stretch` maps to Glide's `centerInside` (`aspectFit`), `centerCrop` (`aspectFill`) and `fitCenter` (`fill`). With `aspectFit` and `aspectFill`, the image is resized to `resize`, then to the view's `width` / `height`, then to the parent's size. Set an explicit size or `resize` for predictable results.
- **Android:** `minZoom` and `maxZoom` are applied when the view is created, so the defaults (`1` and `4`) replace ZoomLayout's own.
- **iOS:** `stretch` sets the image view's content mode. `none` centres the image at its natural size.
- **iOS:** `res://` names are loaded with `UIImage.imageNamed`. Remote URLs are fetched with `ImageSource.fromUrl` and are not cached.
