---
title: Pager
description: A carousel / pager view with item templates, page indicators, peeking, circular mode and autoplay.
---

# Pager

<PluginHeader />

A paging view for NativeScript. On iOS it is built on `UICollectionView` with [CHIPageControl](https://github.com/triniwiz/CHIPageControl) indicators; on Android it uses AndroidX `ViewPager2` (1.0.0) with [PageIndicatorView](https://github.com/adrielcafe/PageIndicatorView). Pages come either from an `items` collection rendered through a template, or from static `PagerItem` children.

## Installation

```bash
npm install @triniwiz/nativescript-pager
```

::: info Prerelease
The repository is on `15.0.0-alpha.4`, published under the `alpha` tag. `latest` is `14.0.2`. To get circular mode wrapping, peeking and the autoplay fixes, install the alpha:

```bash
npm install @triniwiz/nativescript-pager@alpha
```
:::

No platform setup is required. The Android build pulls `PageIndicatorView` from JitPack, and the plugin's `include.gradle` adds that repository for you.

## Usage

### Templated pages

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:pager="@triniwiz/nativescript-pager">
  <pager:Pager items="{{ items }}"
               selectedIndex="0"
               selectedIndexChange="{{ onSelectedIndexChange }}"
               showIndicator="true"
               indicator="worm"
               indicatorColor="#cccccc"
               indicatorSelectedColor="#3d5afe"
               peaking="40"
               spacing="10"
               circularMode="true">
    <pager:Pager.itemTemplate>
      <GridLayout rows="auto, *">
        <Label text="{{ title }}" />
        <Image row="1" src="{{ image }}" stretch="aspectFill" />
      </GridLayout>
    </pager:Pager.itemTemplate>
  </pager:Pager>
</Page>
```

```ts
import { Observable, ObservableArray, PropertyChangeData } from '@nativescript/core';

export class PagerViewModel extends Observable {
  items = new ObservableArray([
    { title: 'First', image: 'https://picsum.photos/id/10/800/600' },
    { title: 'Second', image: 'https://picsum.photos/id/20/800/600' },
    { title: 'Third', image: 'https://picsum.photos/id/30/800/600' },
  ]);

  onSelectedIndexChange(args: PropertyChangeData) {
    console.log('selected', args.value);
  }
}
```

Multiple templates work the same way as in `ListView`: set `itemTemplates` and an `itemTemplateSelector` (an expression string or a `(item, index, items) => string` function).

```xml
<pager:Pager items="{{ items }}" itemTemplateSelector="{{ $index % 2 === 0 ? 'even' : 'odd' }}">
  <pager:Pager.itemTemplates>
    <template key="even">
      <Label text="{{ title }}" backgroundColor="#eeeeee" />
    </template>
    <template key="odd">
      <Label text="{{ title }}" backgroundColor="#dddddd" />
    </template>
  </pager:Pager.itemTemplates>
</pager:Pager>
```

### Static pages

Without `items`, each `PagerItem` child (a `GridLayout`) is one page.

```xml
<pager:Pager selectedIndex="1" showIndicator="true" indicator="worm">
  <pager:PagerItem backgroundColor="red">
    <Label text="First" />
  </pager:PagerItem>
  <pager:PagerItem backgroundColor="white">
    <Label text="Second" />
  </pager:PagerItem>
  <pager:PagerItem backgroundColor="green">
    <Label text="Third" />
  </pager:PagerItem>
</pager:Pager>
```

### Frameworks

::: code-group

```ts [Angular module]
import { NgModule, NO_ERRORS_SCHEMA } from '@angular/core';
import { NativeScriptCommonModule } from '@nativescript/angular';
import { PagerModule } from '@triniwiz/nativescript-pager/angular';
import { SlidesComponent } from './slides.component';

@NgModule({
  imports: [NativeScriptCommonModule, PagerModule],
  declarations: [SlidesComponent],
  schemas: [NO_ERRORS_SCHEMA],
})
export class SlidesModule {}
```

```html [Angular template]
<Pager [items]="items"
       [selectedIndex]="index"
       (selectedIndexChange)="onSelectedIndexChange($event)"
       showIndicator="true"
       indicator="worm">
  <ng-template let-item="item" let-i="index">
    <GridLayout>
      <Label [text]="i + ': ' + item.title"></Label>
    </GridLayout>
  </ng-template>
</Pager>

<!-- Multiple templates -->
<Pager [items]="items" [itemTemplateSelector]="templateSelector">
  <ng-template pagerTemplateKey="even" let-item="item">
    <Label [text]="item.title" backgroundColor="#eeeeee"></Label>
  </ng-template>
  <ng-template pagerTemplateKey="odd" let-item="item">
    <Label [text]="item.title" backgroundColor="#dddddd"></Label>
  </ng-template>
</Pager>

<!-- Static pages -->
<Pager>
  <GridLayout *pagerItem><Label text="First"></Label></GridLayout>
  <GridLayout *pagerItem><Label text="Second"></Label></GridLayout>
</Pager>
```

```ts [Vue 2]
import Vue from 'nativescript-vue';
import Pager from '@triniwiz/nativescript-pager/vue';

Vue.use(Pager);
```

```html [Vue 2 template]
<Pager :items="items"
       :selectedIndex="index"
       @selectedIndexChange="index = $event.object.selectedIndex"
       showIndicator="true"
       indicator="worm">
  <v-template>
    <GridLayout>
      <Label :text="$index + ': ' + item.title" />
    </GridLayout>
  </v-template>
</Pager>

<!-- Static pages -->
<Pager>
  <PagerItem><Label text="First" /></PagerItem>
  <PagerItem><Label text="Second" /></PagerItem>
</Pager>
```

```tsx [React]
import * as React from 'react';
import { Pager, PagerItem } from '@triniwiz/nativescript-pager/react';

const items = [{ title: 'First' }, { title: 'Second' }, { title: 'Third' }];

export function Slides() {
  return (
    <Pager
      items={items}
      selectedIndex={0}
      showIndicator={true}
      indicator="worm"
      onSelectedIndexChange={(args) => console.log(args.value)}
      cellFactory={(item) => <label text={item.title} />}
    />
  );
}

export function StaticSlides() {
  return (
    <Pager selectedIndex={0}>
      <PagerItem><label text="First" /></PagerItem>
      <PagerItem><label text="Second" /></PagerItem>
    </Pager>
  );
}
```

```svelte [Svelte]
<script>
  import { Template } from 'svelte-native/components';
  import PagerViewElement from '@triniwiz/nativescript-pager/svelte';

  PagerViewElement.register();

  let items = [{ title: 'First' }, { title: 'Second' }, { title: 'Third' }];
</script>

<pager {items} selectedIndex={0} on:selectedIndexChange={(e) => console.log(e.value)}>
  <Template let:item>
    <label text={item.title} />
  </Template>
</pager>
```

:::

The Vue binding is a NativeScript-Vue 2 plugin: it registers a `Pager` component (with `v-template` support, exposing `item`, `$index`, `$even` and `$odd`), plus the raw `NativePager` and `PagerItem` elements. On NativeScript-Vue 3, register `Pager` and `PagerItem` from `@triniwiz/nativescript-pager` yourself, see [Registering a view yourself](/guide/frameworks#registering-a-view-yourself).

React multi-template rendering uses `cellFactories` (a `Map<string, { placeholderItem, cellFactory }>`) together with `itemTemplateSelector`. React event props use the `on` prefix (`onSelectedIndexChange`, `onScroll`, `onSwipe`, `onLoadMoreItems`). The React prop `transformers` still works as a deprecated alias of `transformer`. Svelte templates can be keyed with `<Template key="...">` and are passed `item` and `index` props.

## API

### Pager

Extends `ContainerView`. CSS type name: `Pager`.

#### Properties

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `items` | `any[] \| ItemsSource \| ObservableArray` | — | Data for templated pages. `ObservableArray` changes are applied incrementally. |
| `itemTemplate` | `string \| Template` | — | Template used for each item. Without one, each page shows a `Label` bound to the item. |
| `itemTemplates` | `string \| KeyedTemplate[]` | — | Keyed templates for multi-template pagers. |
| `itemTemplateSelector` | `string \| (item, index, items) => string` | — | Returns the template key for an item. String values are binding expressions; `$index` is available. |
| `itemIdGenerator` | `(item, index, items) => number` | index | Stable item IDs. Android only. |
| `selectedIndex` | `number` | `-1` | Current page. Coerced into `0..count-1` once there are pages. Always a real item index, even in `circularMode`. |
| `orientation` | `'horizontal' \| 'vertical'` | `'horizontal'` | Scroll axis. |
| `peaking` | `Length \| string` | `0` | Space reserved at both ends of the scroll axis so neighbouring pages show through. Accepts dip, `px` and `%`. |
| `spacing` | `Length \| string` | `0` | Gap between pages. Accepts dip, `px` and `%`. |
| `perPage` | `number` | `1` | Pages visible at once. iOS only. |
| `circularMode` | `boolean` | `false` | Infinite paging: swiping past either end continues at the other. |
| `autoPlay` | `boolean` | `false` | Advance automatically. Requires `items` (not static `PagerItem` children). |
| `autoPlayDelay` | `number` | `3000` | Milliseconds between automatic advances. |
| `disableSwipe` | `boolean` | `false` | Disable user swiping. |
| `disableAnimation` | `boolean` | `false` | Jump instead of animating when `selectedIndex` changes. |
| `showIndicator` | `boolean` | `false` | Show the page indicator. |
| `indicator` | `Indicator` | `'none'` | Indicator animation style. |
| `indicatorColor` | `Color \| string` | — | Colour of the unselected dots. iOS defaults to white. |
| `indicatorSelectedColor` | `Color \| string` | — | Colour of the selected dot. iOS defaults to white. |
| `transformer` | `string` | — | Space-separated page transformers. Only `'scale'` (`Transformer.SCALE`) exists. Android only. |
| `loadMoreCount` | `number` | `1` | How many pages before the last one `loadMoreItems` fires. On iOS, `-1` disables it. |
| `enableEvents` | `boolean` | `false` | Enables the swipe and scroll events listed below. |
| `pagesCount` | `number` | `0` | ViewPager2 offscreen page limit. `0` means 3. Android only. |
| `iosOverflowSafeArea` | `boolean` | | Inherited. When enabled on iOS, pages are sized to include the safe area insets. |
| `itemCount` | `number` | | Read-only. Native page count, including the two clone pages in `circularMode`. |
| `lastIndex` | `number` | | Read-only. Highest valid real item index. |
| `ios` | `UIView` | | Read-only. Native container view (iOS). |
| `android` | `android.widget.RelativeLayout` | | Read-only. Native container view (Android). |
| `pager` | `UICollectionView \| ViewPager2` | | Read-only. The underlying native pager. |
| `indicatorView` | `CHIPageControl \| PageIndicatorView2` | | Read-only. The native indicator view. |

`canGoLeft`, `canGoRight` and `cache` appear in the typings but nothing in the implementation reads them.

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `scrollToIndexAnimated(index: number, animate: boolean)` | `void` | Scroll to a real item index. |
| `refresh()` | `void` | Reload all pages. |
| `getChildView(index: number)` | `PagerItem` | The static `PagerItem` at `index`. Returns `undefined` for templated pagers. |
| `eachChildView(callback: (child: View) => boolean)` | `void` | Iterate the realized page views. |
| `toNativeIndex(realIndex: number)` | `number` | Real item index to native page index (adds 1 in `circularMode`). |
| `toRealIndex(nativeIndex: number)` | `number` | Native page index to real item index. Clone pages map to the item they mirror. |

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `selectedIndexChange` | `PropertyChangeData` (`value`, `oldValue`) | The selected page changed, from a swipe or in code. |
| `selectedIndexChanged` | `EventData` + `oldIndex`, `newIndex` | Same change, with index-named fields. |
| `itemLoading` | `ItemEventData` + `bindingContext` | A page is being bound. Set `args.view` to supply your own view. |
| `itemDisposing` | `ItemEventData` | A recycled cell is dropping its view. iOS only. |
| `loadMoreItems` | `EventData` | The pager reached `lastIndex - loadMoreCount`. |
| `scroll` | `EventData` + `scrollX`, `scrollY` (dip); Android also passes `selectedIndex` | The pager scrolled. |
| `swipeStart` | `EventData` | The user started dragging. |
| `swipeOver` | `EventData` | Dragging continues. |
| `swipeEnd` | `EventData` | The user released the drag. Requires `enableEvents` on both platforms. |
| `swipe` | `EventData` | iOS: a programmatic scroll animation finished. Android: a page was selected. |

On Android, `scroll`, `swipe`, `swipeStart`, `swipeOver` and `swipeEnd` only fire when `enableEvents` is `true`. On iOS only `swipeEnd` needs it.

The static event-name fields are `Pager.selectedIndexChangeEvent`, `Pager.selectedIndexChangedEvent`, `Pager.scrollEvent`, `Pager.swipeEvent`, `Pager.swipeStartEvent`, `Pager.swipeOverEvent`, `Pager.swipeEndEvent`, `Pager.loadMoreItemsEvent` and `Pager.itemLoadingEvent`.

### PagerItem

A `GridLayout` subclass. Each child `PagerItem` of a `Pager` without `items` is one page.

### ItemEventData

```ts
interface ItemEventData {
  eventName: string;
  object: Pager;
  index: number;
  view: View;
  android: any; // RecyclerView.ViewHolder on Android
  ios: any; // PagerCell (UICollectionViewCell) on iOS
}
```

### Indicator

| Member | Value | iOS | Android |
| --- | --- | --- | --- |
| `Indicator.None` | `'none'` | Aji | `NONE` |
| `Indicator.Worm` | `'worm'` | Aleppo | `WORM` |
| `Indicator.Fill` | `'fill'` | Chimayo | `FILL` |
| `Indicator.Swap` | `'swap'` | Puya | `SWAP` |
| `Indicator.THIN_WORM` | `'thin_worm'` | Jalapeno | `THIN_WORM` |
| `Indicator.Flat` | `'flat'` | Jaloro | not supported |

`Indicator.Disabled` (`'disable'`) hides the indicator, as does `showIndicator="false"`.

### Transformer

| Member | Value |
| --- | --- |
| `Transformer.SCALE` | `'scale'` |

### Helpers

`PagerLog(message)` and `PagerError(message)` write to the `ns-pager` trace category.

## Peeking and spacing

`peaking` reserves space at both ends of the scroll axis, so the previous and next pages show through while the current page stays centred. Each page is sized to:

```
(viewport - 2 * peaking - spacing * (perPage - 1)) / perPage
```

On Android, a non-zero `peaking` turns off clipping on the `ViewPager2` and raises the offscreen page limit to at least 2, so neighbours are laid out.

## Circular mode

With `circularMode="true"`, the native pager gets two extra clone pages: the leading clone mirrors the last item and the trailing clone mirrors the first. When a scroll settles on a clone, the pager jumps to the real page without animation. `selectedIndex`, the indicator and the `index` passed to `itemLoading` all use real item indexes. Autoplay in circular mode animates forward through the wrap instead of jumping back to the start.

## Platform notes

- `perPage` only affects iOS. `transformer`, `pagesCount` and `itemIdGenerator` only affect Android.
- `itemDisposing` is only emitted on iOS.
- `Indicator.Flat` only exists on iOS. On Android the previous animation type stays.
- On Android, the indicator sits bottom-centre with a 10-point bottom margin. On iOS it is centred near the bottom edge.
