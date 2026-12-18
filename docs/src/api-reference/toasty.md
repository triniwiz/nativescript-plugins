---
title: Toasty
description: Customizable toast messages built on Toast-Swift on iOS and Material Snackbar on Android.
---

# Toasty

<PluginHeader />

Short, non-blocking messages with configurable position, duration, colors and offsets. On iOS it uses [Toast-Swift](https://github.com/triniwiz/Toast-Swift) (a fork installed from Git via CocoaPods). On Android it uses a Material Components `Snackbar` attached to the current activity's content view, styled to look like a toast.

## Installation

```bash
npm install @triniwiz/nativescript-toasty
```

The Android side depends on `com.google.android.material:material`, defaulting to `1.3.0`. To align it with other plugins, set `androidXMaterial` in `App_Resources/Android/before-plugins.gradle`:

```groovy
ext {
  androidXMaterial = "1.12.0"
}
```

## Usage

```ts
import { Color } from '@nativescript/core';
import { ToastDuration, ToastPosition, Toasty } from '@triniwiz/nativescript-toasty';

new Toasty({ text: 'Saved' }).show();

new Toasty({ text: 'Upload failed' })
  .setToastDuration(ToastDuration.LONG)
  .setToastPosition(ToastPosition.TOP)
  .setTextColor(new Color('white'))
  .setBackgroundColor('#d32f2f')
  .show();
```

Configure everything through the constructor, or set properties before calling `show()`:

```ts
import { ToastDuration, ToastPosition, Toasty } from '@triniwiz/nativescript-toasty';

const toast = new Toasty({
  text: 'You are offline',
  position: ToastPosition.BOTTOM,
  duration: ToastDuration.LONG,
  yAxisOffset: 40,
  tapToDismiss: true,
  ios: {
    cornerRadius: 20,
    displayShadow: true,
    shadowColor: '#000000',
    messageNumberOfLines: 2,
  },
  android: {
    onShown: () => console.log('shown'),
    onHidden: () => console.log('hidden'),
  },
});

toast.textColor = '#ffffff';
toast.backgroundColor = '#323232';
toast.show();

setTimeout(() => toast.cancel(), 1000);
```

## API

### Toasty

```ts
new Toasty(opts: ToastyOptions)
```

`show()` throws if `text` was not provided. The text cannot be changed after construction.

#### Properties

| Property | Type | Description |
| --- | --- | --- |
| `position` | `ToastPosition` | Where the toast appears. Default `BOTTOM`. |
| `duration` | `ToastDuration` | How long it stays visible. Default `SHORT`. |
| `textColor` | `Color \| string` | Message color. Default `white`. |
| `backgroundColor` | `Color \| string` | Background color. Default `black`. |
| `xAxisOffset` | `CoreTypes.LengthType \| number` | Horizontal offset. Numbers are DIPs; strings like `'10px'` / `'10dip'` and `{ value, unit }` lengths are accepted. |
| `yAxisOffset` | `CoreTypes.LengthType \| number` | Vertical offset, same units as `xAxisOffset`. |
| `width` | `number` (read-only) | Measured width of the toast in DIPs. |
| `height` | `number` (read-only) | Measured height of the toast in DIPs. |

Setting `position`, `duration`, `textColor` or `backgroundColor` to a falsy value is ignored.

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `show()` | `void` | Shows the toast. |
| `cancel()` | `void` | Hides the toast. On iOS this hides every visible toast in the same container and clears the queue. |
| `setToastPosition(value: ToastPosition)` | `this` | Sets the position. Chainable. |
| `setToastDuration(value: ToastDuration)` | `this` | Sets the duration. Chainable. |
| `setTextColor(value: Color \| string)` | `this` | Sets the message color. Chainable. |
| `setBackgroundColor(value: Color \| string)` | `this` | Sets the background color. Chainable. On Android this replaces the Snackbar's rounded background with a flat one. |

### ToastyOptions

| Option | Type | Description |
| --- | --- | --- |
| `text` | `string` | Message text. Required. |
| `duration` | `ToastDuration` | Display duration. |
| `position` | `ToastPosition` | Screen position. |
| `textColor` | `Color \| string` | Message color. |
| `backgroundColor` | `Color \| string` | Background color. |
| `xAxisOffset` | `CoreTypes.LengthType \| number` | Horizontal offset. |
| `yAxisOffset` | `CoreTypes.LengthType \| number` | Vertical offset. |
| `tapToDismiss` | `boolean` | Dismiss the toast when it is tapped. Default `false`. |
| `anchorView` | `View \| UIView \| android.view.View` | View to anchor the toast to. On iOS the toast is shown inside this view; on Android it is shown above it, and `position` and the offsets are ignored. |
| `ios.cornerRadius` | `number` | Corner radius. iOS only. |
| `ios.displayShadow` | `boolean` | Draws a shadow under the toast. iOS only. |
| `ios.shadowColor` | `Color \| string` | Shadow color, used when `displayShadow` is `true`. iOS only. |
| `ios.messageNumberOfLines` | `number` | Maximum number of lines for the message. iOS only. |
| `android.onShown` | `() => void` | Called when the toast becomes visible. Android only. |
| `android.onHidden` | `() => void` | Called when the toast is dismissed. Android only. |

### ToastDuration

| Member | Value | iOS | Android |
| --- | --- | --- | --- |
| `ToastDuration.SHORT` | `'short'` | 2 s | 2 s |
| `ToastDuration.LONG` | `'long'` | 4 s | 3 s |

### ToastPosition

| Member | Value |
| --- | --- |
| `ToastPosition.TOP` | `'top'` |
| `ToastPosition.TOP_LEFT` | `'topLeft'` |
| `ToastPosition.TOP_RIGHT` | `'topRight'` |
| `ToastPosition.CENTER` | `'center'` |
| `ToastPosition.CENTER_LEFT` | `'centerLeft'` |
| `ToastPosition.CENTER_RIGHT` | `'centerRight'` |
| `ToastPosition.BOTTOM` | `'bottom'` |
| `ToastPosition.BOTTOM_LEFT` | `'bottomLeft'` |
| `ToastPosition.BOTTOM_RIGHT` | `'bottomRight'` |

## Platform notes

- **iOS**: each `Toasty` keeps its own style, position and duration, so several instances can be configured up front without affecting each other.
- **iOS**: without `anchorView`, the toast is shown in the topmost frame's view controller. On iPhone it is shown over a presented modal; on iPad it stays on the presenting controller. If there is no frame yet, the key window is used.
- **iOS**: toasts are queued; `cancel()` clears the queue as well.
- **Android**: the Snackbar is created in the constructor against the foreground activity, so construct the `Toasty` after the activity exists (not at module load time).
- **Android**: the `ios` options have no effect. `onShown` / `onHidden` work on all API levels because they come from the Snackbar callback.
