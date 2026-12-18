---
title: Popup
description: Show any NativeScript view in a popup anchored to another view.
---

# Popup

<PluginHeader />

Shows a NativeScript view, a native view or an XML template in a popup anchored to a source view. On iOS it presents a `UIViewController` with the `UIModalPresentationStyle.Popover` style (as a popover on iPhone too). On Android it uses `android.widget.PopupWindow`, shown as a drop-down below the source.

## Installation

```bash
npm install @triniwiz/nativescript-popup
```

No platform setup is required.

## Usage

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd">
  <StackLayout class="p-20">
    <Button text="Options" tap="openMenu" />
  </StackLayout>
</Page>
```

```ts
import { Button, EventData, Label, StackLayout } from '@nativescript/core';
import { Popup } from '@triniwiz/nativescript-popup';

const popup = new Popup({
  width: 220,
  height: 120,
  unit: 'dp',
  backgroundColor: '#ffffff',
  borderRadius: 12,
  elevation: 8,
});

export function openMenu(args: EventData) {
  const content = new StackLayout();
  content.padding = 16;

  const title = new Label();
  title.text = 'Delete this item?';
  content.addChild(title);

  const confirm = new Button();
  confirm.text = 'Delete';
  confirm.on('tap', () => popup.hidePopup('delete'));
  content.addChild(confirm);

  popup.showPopup<string>(args.object, content).then((result) => {
    console.log('popup closed with', result);
  });
}
```

### Loading an XML template

Pass a module path instead of a view to build the content with `Builder.load`. A leading `~` resolves against the app folder.

```ts
popup.showPopup(args.object, '~/popups/menu');
```

The package ships no Angular, Vue, React or Svelte bindings. `Popup` is a plain class, so it can be used from any flavor by passing it a `View` instance as the source.

## API

### Popup

```ts
new Popup(options?: PopupOptions)
```

Options are copied onto a `PopupOptions` instance at construction time; create a new `Popup` to change them.

| Method | Returns | Description |
| --- | --- | --- |
| `showPopup<T = any>(source, view)` | `Promise<T>` | Shows `view` anchored to `source`. Resolves when the popup closes: with the value passed to `hidePopup`, or `undefined` when the user dismisses it. |
| `hidePopup(data?: any)` | `void` | Dismisses the popup. `data` becomes the resolved value of the pending `showPopup` promise. |

`showPopup` arguments:

| Argument | Accepted values |
| --- | --- |
| `source` | A NativeScript `View`, or a native view (`UIView` on iOS, `android.view.View` on Android). |
| `view` | A NativeScript `View`, a native view (`UIView` / `android.view.View`), or a string module path to an XML file. |

### PopupOptions

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `width` | `number` | iOS: 300 (400 on tablets), Android: 400 dp | Popup width in `unit`. |
| `height` | `number` | iOS: 100 (320 on tablets), Android: 320 dp | Popup height in `unit`. |
| `unit` | `'dp' \| 'px' \| '%'` | `'dp'` | Unit for `width` / `height`. `%` is relative to the screen size. |
| `backgroundColor` | `string` | `'#fff'` | Background color of the popup. |
| `outsideTouchble` | `boolean` | `true` | Whether a tap outside the popup dismisses it. Note the spelling. |
| `hideArrow` | `boolean` | `false` | Hides the popover arrow. iOS only. |
| `borderRadius` | `number` | | Corner radius in device pixels. Android only. |
| `elevation` | `number` | | Shadow elevation in device pixels. Android only. |

If only one of `width` / `height` is set, the other is derived from the screen aspect ratio.

## Platform notes

- **iOS**: the popover arrow points at the source view; it is always presented as a popover, including on iPhone.
- **iOS**: when `view` is a raw `UIView`, no size is applied; set its frame yourself.
- **Android**: the popup is shown with `showAsDropDown`, directly below the source view.
