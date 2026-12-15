---
title: Nested ScrollView
description: A ScrollView backed by AndroidX NestedScrollView so nested scrolling children work on Android.
---

# Nested ScrollView

<PluginHeader />

A drop-in scroll container for layouts that contain other scrolling views. On Android it wraps `androidx.core.widget.NestedScrollView`, which cooperates with nested scrolling children instead of stealing their touches. On iOS, where `UIScrollView` already handles nesting, it is the regular NativeScript `ScrollView`.

## Installation

```bash
npm install @triniwiz/nativescript-nested-scrollview
```

No platform setup is required. `androidx.core` ships with every NativeScript Android app.

## Usage

Register the namespace on the page and use `NestedScrollView` the same way you would use `ScrollView`. Like `ScrollView`, it takes a single child.

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:ns="@triniwiz/nativescript-nested-scrollview">
  <ns:NestedScrollView scroll="{{ onScroll }}">
    <StackLayout>
      <Label text="First" />
      <ScrollView height="200">
        <Repeater items="{{ items }}">
          <Repeater.itemTemplate>
            <Label text="{{ name }}" />
          </Repeater.itemTemplate>
        </Repeater>
      </ScrollView>
      <Label text="Second" />
      <ScrollView height="200">
        <Repeater items="{{ others }}">
          <Repeater.itemTemplate>
            <Label text="{{ name }}" />
          </Repeater.itemTemplate>
        </Repeater>
      </ScrollView>
    </StackLayout>
  </ns:NestedScrollView>
</Page>
```

```ts
import { EventData, ScrollEventData, fromObject } from '@nativescript/core';
import { NestedScrollView } from '@triniwiz/nativescript-nested-scrollview';

const items = Array.from({ length: 30 }, (_, i) => ({ name: `Item ${i}` }));

export function navigatingTo(args: EventData) {
  const page = args.object as any;
  page.bindingContext = fromObject({
    items,
    others: items,
    onScroll(event: ScrollEventData) {
      console.log('scrollY', event.scrollY);
    },
  });
}

export function scrollToTop(view: NestedScrollView) {
  view.scrollToVerticalOffset(0, true);
}
```

The package ships no Angular, Vue, React or Svelte bindings. Register `NestedScrollView` yourself as shown in [Registering a view yourself](/guide/frameworks#registering-a-view-yourself).

## API

### NestedScrollView

Extends `ContentView` on Android and `ScrollView` on iOS.

#### Properties

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `orientation` | `'vertical' \| 'horizontal'` | `'vertical'` | Scroll direction. See the platform notes for Android. |
| `scrollBarIndicatorVisible` | `boolean` | `true` | Shows or hides the scroll bar for the current orientation. |
| `horizontalOffset` | `number` (read-only) | | Current horizontal scroll offset in DIPs. |
| `verticalOffset` | `number` (read-only) | | Current vertical scroll offset in DIPs. |
| `scrollableWidth` | `number` (read-only) | | How far the content can scroll horizontally (content width minus viewport width) in DIPs. `0` unless `orientation` is `horizontal`. |
| `scrollableHeight` | `number` (read-only) | | How far the content can scroll vertically (content height minus viewport height) in DIPs. `0` unless `orientation` is `vertical`. |

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `scrollToVerticalOffset(value: number, animated: boolean)` | `void` | Scrolls to `value` DIPs from the top. No-op unless `orientation` is `vertical`. |
| `scrollToHorizontalOffset(value: number, animated: boolean)` | `void` | Scrolls to `value` DIPs from the left. No-op unless `orientation` is `horizontal`. |

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `scroll` (`NestedScrollView.scrollEvent`) | `ScrollEventData` (`object`, `scrollX`, `scrollY`) | Fired whenever the scroll position changes. `object` is the view; offsets are in DIPs. |

## Platform notes

- **iOS**: `NestedScrollView` is a plain subclass of the core `ScrollView`, so every `ScrollView` property, method and event is available and behaves identically.
- **Android**: `androidx.core.widget.NestedScrollView` only scrolls vertically. Setting `orientation="horizontal"` does not make it scroll horizontally; use a regular `ScrollView` for horizontal content.
- **Android**: only the core properties listed above are implemented. `ScrollView`-only members such as `isScrollEnabled` are not available.
