---
title: Yoga Layout
description: A flexbox container view laid out by Facebook's Yoga engine.
---

# Yoga Layout

<PluginHeader />

A flexbox container view laid out by [Yoga](https://www.yogalayout.dev/). On iOS it uses `YogaKit` (`~> 2.0.1`) and on Android `com.facebook.yoga:yoga` (3.1.0) with a bundled `YogaLayout`. Layout follows React Native's flexbox semantics, including `position: absolute`, `start` / `end`, `aspectRatio` and the `paddingHorizontal` / `marginVertical` shorthands.

## Installation

```bash
npm install @triniwiz/nativescript-yogalayout
```

No platform setup is required. The CocoaPod and the Gradle dependency are added automatically.

## Usage

The plugin exports one view class, `View`. Flex properties can be set as attributes or in CSS.

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:yg="@triniwiz/nativescript-yogalayout">
  <yg:View flexDirection="column" padding="16">
    <yg:View width="200" height="200" margin="24">
      <Image src="https://picsum.photos/id/1015/400/400" stretch="aspectFill" width="200" height="200" />
      <yg:View position="absolute" bottom="0" left="0" right="0" padding="6" backgroundColor="rgba(0, 0, 0, 0.5)">
        <Label text="Title" color="white" fontSize="20" />
        <Label text="Subtitle" color="white" />
      </yg:View>
    </yg:View>

    <yg:View flexDirection="row" justifyContent="space-between" height="60">
      <yg:View flex="0.3" backgroundColor="green" />
      <yg:View flex="0.5" backgroundColor="orange" />
    </yg:View>
  </yg:View>
</Page>
```

```css
.row {
  flex-direction: row;
  justify-content: space-between;
  align-items: center;
  padding-horizontal: 12;
}
```

### Frameworks

::: code-group

```ts [Angular]
import { NgModule } from '@angular/core';
import { YogaLayoutModule } from '@triniwiz/nativescript-yogalayout/angular';

@NgModule({
  imports: [YogaLayoutModule],
})
export class FeatureModule {}
```

```html [Angular template]
<View flexDirection="row" justifyContent="space-between" padding="12">
  <Label text="Left"></Label>
  <Label text="Right"></Label>
</View>
```

```ts [Vue 2]
import Vue from 'nativescript-vue';
import YogaLayout from '@triniwiz/nativescript-yogalayout/vue';

Vue.use(YogaLayout);
```

```html [Vue 2 template]
<View flexDirection="row" justifyContent="space-between" padding="12">
  <Label text="Left" />
  <Label text="Right" />
</View>
```

```tsx [React]
import * as React from 'react';
import { registerYogaLayout } from '@triniwiz/nativescript-yogalayout/react';

registerYogaLayout();

export function Card() {
  return (
    <yoga flexDirection="column" padding={16}>
      <yoga flexDirection="row" justifyContent="space-between">
        <label text="Left" />
        <label text="Right" />
      </yoga>
      <yoga position="absolute" bottom={10} right={10} width={100} height={100} backgroundColor="yellow">
        <label text="Absolute" />
      </yoga>
    </yoga>
  );
}
```

```svelte [Svelte]
<script>
  import '@triniwiz/nativescript-yogalayout/svelte';
</script>

<view flexDirection="row" justifyContent="space-between" padding="12">
  <label text="Left" />
  <label text="Right" />
</view>
```

:::

Angular, Vue and Svelte register the element as `View` (`view` in Svelte). React registers it as `yoga`. In React, call `registerYogaLayout()` in your entry file before `ReactNativeScript.start`.

The Vue binding is a NativeScript-Vue 2 plugin (`Vue.registerElement('View', ...)`). On NativeScript-Vue 3, register `View` from `@triniwiz/nativescript-yogalayout` yourself, see [Registering a view yourself](/guide/frameworks#registering-a-view-yourself).

### React Native compatibility components

::: warning Unreleased
These components exist in the repository, but they aren't in the published `0.4.1` package. In `0.4.1`, the React entry point only exports `registerYogaLayout`.
:::

`@triniwiz/nativescript-yogalayout/react` also exports a few React Native-style components that map RN props and styles (including `onPress`) onto NativeScript views:

| Export | Renders |
| --- | --- |
| `View` | `<yoga>` with RN defaults (`flexDirection="column"`, `flexShrink={0}`, `alignContent="flex-start"`) |
| `Text` | `<textView>`. Multiple children are laid out in a row. |
| `TextInput` | `<textField>` |
| `Button` | `<button>`. `title` maps to `text`. |

```tsx
import * as React from 'react';
import { View, Text, Button } from '@triniwiz/nativescript-yogalayout/react';

export function Hello() {
  return (
    <View style={{ padding: 16 }}>
      <Text>Hello</Text>
      <Button title="Tap" onPress={() => console.log('tapped')} />
    </View>
  );
}
```

## API

### View

Extends NativeScript's `View`. CSS type name: `View`.

#### Container properties

These are registered as CSS properties, so they work as attributes, inline `style`, or stylesheet rules (CSS name in parentheses).

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `flexDirection` (`flex-direction`) | `FlexDirection` | `'row'` | Main axis. |
| `justifyContent` (`justify-content`) | `FlexJustify` | `'flex-start'` | Main-axis distribution. |
| `alignItems` (`align-items`) | `FlexAlignItems` | `'stretch'` | Cross-axis alignment of children. |
| `alignContent` (`align-content`) | `FlexAlignContent` | — | Alignment of wrapped lines. |
| `flexWrap` (`flex-wrap`) | `FlexWrap` | `'no-wrap'` | Line wrapping. |
| `overflow` (`overflow`) | `Overflow` | `'visible'` | Overflow behaviour. |
| `direction` (`direction`) | `Direction` | `'inherit'` | Layout direction (`ltr` / `rtl`). |
| `paddingHorizontal` (`padding-horizontal`) | `Length` | — | Left and right padding. |
| `paddingVertical` (`padding-vertical`) | `Length` | — | Top and bottom padding. |

The standard `padding*` properties also go to Yoga.

#### Item properties

These apply to a `View` and to any NativeScript view placed directly inside one (for example a `Label` with `flex="1"` or `alignSelf="center"`).

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `flex` (`flex`) | `number` | `1` | Flex factor. |
| `flexGrow` (`flex-grow`) | `number` | `0` | Grow factor. |
| `flexShrink` (`flex-shrink`) | `number` | `1` | Shrink factor. |
| `flexBasis` (`flex-basis`) | `Length \| 'auto'` | `'auto'` | Initial main size. |
| `alignSelf` (`align-self`) | `FlexAlignSelf` | `'auto'` | Overrides the parent's `alignItems`. |
| `position` (`position`) | `Position` | `'relative'` | `absolute` takes the view out of the flow and positions it with `left` / `top` / `right` / `bottom`. |
| `left`, `top`, `right`, `bottom` | `Length` | — | Offsets. |
| `start`, `end` | `Length` | — | Direction-aware horizontal offsets. |
| `width`, `height` | `Length \| 'auto'` | — | Size. Percentages are supported. |
| `minWidth`, `minHeight` (`min-width`, `min-height`) | `Length` | `'none'` | Minimum size. |
| `maxWidth`, `maxHeight` (`max-width`, `max-height`) | `Length` | `'none'` | Maximum size. |
| `marginHorizontal` (`margin-horizontal`) | `Length` | — | Left and right margin. |
| `marginVertical` (`margin-vertical`) | `Length` | — | Top and bottom margin. |
| `aspectRatio` | `number` | — | Width / height ratio. A view property, not CSS. |

Numbers are device-independent pixels. Strings such as `'50%'`, `'10px'` and `'auto'` are also accepted.

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `addChild(view: View)` | `void` | Append a child. |
| `addChildren(views: View[])` | `void` | Append several children. |
| `removeChild(view: View)` | `void` | Remove a child. |
| `removeAllChildren()` | `void` | Remove every child. |
| `getChildAt(index: number)` | `View` | The child at `index`. |
| `getChildIndex(view: View)` | `number` | Index of `view`, or `-1`. |
| `getChildrenCount()` | `number` | Number of children. |

#### Native access

| Property | Type | Description |
| --- | --- | --- |
| `ios` | `UIView` | The yoga-enabled `UIView`. Its `yoga` property is the `YGLayout`. |
| `android` | `com.facebook.yoga.android.YogaLayout` | The native layout. |
| `yogaNode` | `com.facebook.yoga.YogaNode` | The root Yoga node. Android only. |

### Enums

All of these are exported from `@triniwiz/nativescript-yogalayout`.

| Enum | Values |
| --- | --- |
| `FlexDirection` | `Row` `'row'`, `RowReverse` `'row-reverse'`, `Column` `'column'`, `ColumnReverse` `'column-reverse'` |
| `FlexJustify` | `FlexStart`, `Center`, `FlexEnd`, `SpaceBetween`, `SpaceAround`, `SpaceEvenly` |
| `FlexAlignItems` | `FlexStart`, `FlexEnd`, `Center`, `Stretch`, `BaseLine` |
| `FlexAlignSelf` | `Auto`, `FlexStart`, `FlexEnd`, `Center`, `Stretch`, `BaseLine` |
| `FlexAlignContent` | `Stretch`, `FlexStart`, `Center`, `FlexEnd`, `SpaceBetween`, `SpaceAround` |
| `FlexWrap` | `Wrap` `'wrap'`, `NoWrap` `'no-wrap'`, `WrapReverse` `'wrap-reverse'` |
| `Overflow` | `Visible`, `Hidden`, `Scroll` |
| `Position` | `Relative`, `Absolute` |
| `Direction` | `Inherit`, `Ltr`, `Rtl` |

The string values are the kebab-case CSS keywords, for example `'space-between'` and `'flex-start'`.

## Platform notes

- `flex` is registered on `Style` with a default of `1`, so every child of a yoga `View` gets `flex: 1` unless you set it. Use `flex="0"` for children that should keep their intrinsic size.
- The item properties of plain NativeScript children (`flex`, `flexGrow`, `flexShrink`, `alignSelf`, `position`, `direction` and min/max sizes) are read when the child is added. Changing them afterwards does not relayout the child.
- The element name `View` (Angular, Vue, Svelte) is generic. Avoid registering another element with the same name.
- `flexWrap` uses the value `'no-wrap'`, not CSS's `nowrap`.
