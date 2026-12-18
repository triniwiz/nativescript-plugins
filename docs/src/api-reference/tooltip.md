---
title: Tooltip
description: Text tooltips anchored to any view, using SexyTooltip on iOS and Balloon on Android.
---

# Tooltip

<PluginHeader />

Shows a text tooltip pointing at a view. On iOS it wraps the [SexyTooltip](https://github.com/calmcom/SexyTooltip) CocoaPod (unpinned). On Android it wraps [Balloon](https://github.com/skydoves/Balloon) `1.3.3` (`com.github.skydoves:balloon`).

## Installation

```bash
npm install @triniwiz/nativescript-tooltip
```

No platform setup is required. The pod and Gradle dependency are added by the plugin.

## Usage

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd">
  <StackLayout class="p-20">
    <Button text="What's this?" tap="showTip" />
  </StackLayout>
</Page>
```

```ts
import { EventData, View } from '@nativescript/core';
import { ToolTip } from '@triniwiz/nativescript-tooltip';

export function showTip(args: EventData) {
  const tip = new ToolTip(args.object as View, {
    text: 'Saves the draft without publishing it',
    position: 'top',
    textColor: 'white',
    backgroundColor: '#1565c0',
    textSize: 14,
    padding: 8,
    radius: 6,
    duration: 3000,
    dismissOnTap: true,
    dismissOnTapOutside: true,
    onShow: () => console.log('shown'),
    onClick: () => console.log('tapped'),
    onDismiss: () => console.log('dismissed'),
  });
  tip.show();
}
```

`ToolTip` is a plain class and works from any flavor; pass it the NativeScript `View` you want to anchor to.

## API

### ToolTip

```ts
new ToolTip(view: View | UIView | android.view.View, config: ToolTipConfig)
```

`view` is the anchor: a NativeScript `View`, or a native view (`UIView` on iOS, `android.view.View` on Android). It must have a native view, so create the tooltip after the anchor is loaded.

| Method | Returns | Description |
| --- | --- | --- |
| `show()` | `void` | Shows the tooltip next to the anchor. |
| `hide()` | `void` | Dismisses the tooltip. |

### ToolTipConfig

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `text` | `string` | | Tooltip text. Required. |
| `position` | `ToolTipPosition` | automatic | Side of the anchor the tooltip appears on. |
| `showArrow` | `boolean` | `true` | Draws the arrow pointing at the anchor. |
| `textColor` | `string` | | Text color. |
| `backgroundColor` | `string` | | Bubble color. |
| `textSize` | `number` | | Font size (points on iOS, sp on Android). |
| `padding` | `number` | | Inner padding on all sides. |
| `arrowSize` | `number` | | Arrow size (arrow height on iOS). |
| `radius` | `number` | | Corner radius. |
| `duration` | `number` | | Auto-dismiss delay in milliseconds. Stays until dismissed if omitted. |
| `dismissOnTap` | `boolean` | `true` | Dismiss when the tooltip itself is tapped. |
| `dismissOnTapOutside` | `boolean` | `false` | Dismiss when the user taps outside the tooltip. The tap still reaches the view underneath. |
| `width` | `number` | | Tooltip width in DIPs; text wraps to fit. On iOS this is the content width including `padding`. |
| `onShow` | `() => void` | | Called when the tooltip is presented. |
| `onClick` | `() => void` | | Called when the tooltip is tapped. |
| `onDismiss` | `() => void` | | Called when the tooltip is dismissed. |

### ToolTipPosition

```ts
type ToolTipPosition = 'left' | 'up' | 'right' | 'down' | 'top' | 'bottom';
```

`'up'` is an alias for `'top'` and `'down'` for `'bottom'`. When `position` is unset, iOS picks any side that fits and Android shows the tooltip below the anchor.

## Platform notes

- **iOS**: only one tooltip is shown at a time; presenting a new one dismisses the previous one.
- **iOS**: without `width`, the bubble sizes itself to its text, up to the size of the anchor's container.
- Calling `show()` again on the same `ToolTip` replaces the visible tooltip.
- **Android**: `onShow` is wired to Balloon's initialized listener, so it fires when the balloon's content view is created for display.
- **Android**: the tooltip is created against the foreground activity at construction time.
