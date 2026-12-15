---
title: Star Ratings
description: A star rating view backed by Cosmos on iOS and RatingBar on Android.
---

# Star Ratings

<PluginHeader />

A star rating view for displaying or collecting a rating. On iOS it wraps [Cosmos](https://github.com/triniwiz/Cosmos) (a fork of `evgenyneu/Cosmos`, installed from Git via CocoaPods). On Android it wraps `android.widget.RatingBar`.

## Installation

```bash
npm install @triniwiz/nativescript-star-ratings
```

No platform setup is required. The `Cosmos` pod is pulled in by the plugin's Podfile.

## Usage

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:ui="@triniwiz/nativescript-star-ratings">
  <StackLayout class="p-20">
    <Label text="{{ 'Rating: ' + value }}" />
    <ui:StarRating
      value="{{ value }}"
      max="5"
      fillMode="half"
      updateOnTouch="true"
      emptyColor="white"
      emptyBorderColor="black"
      filledColor="orange"
      filledBorderColor="black"
      valueChange="{{ onValueChange }}" />
  </StackLayout>
</Page>
```

```ts
import { EventData, PropertyChangeData, fromObject } from '@nativescript/core';

export function navigatingTo(args: EventData) {
  const page = args.object as any;
  page.bindingContext = fromObject({
    value: 3,
    onValueChange(event: PropertyChangeData) {
      console.log('rating', event.value);
    },
  });
}
```

To display a read-only rating, set `indicator="true"`. On iOS touch input also requires `updateOnTouch="true"`.

The colors are CSS properties too, so they can be set from a stylesheet:

```css
.rating {
  filled-color: #ffb300;
  empty-color: #eeeeee;
  filled-border-color: #ffb300;
  empty-border-color: #bdbdbd;
}
```

The package ships no Angular, Vue, React or Svelte bindings. Register `StarRating` yourself as shown in [Registering a view yourself](/guide/frameworks#registering-a-view-yourself).

## API

### StarRating

Extends `View`.

| Property | Type | Default | Platforms | Description |
| --- | --- | --- | --- | --- |
| `value` | `number` | `1` | iOS, Android | Current rating. Updated when the user changes the rating. |
| `max` | `number` | `5` | iOS, Android | Number of stars. |
| `fillMode` | `FillMode \| 'full' \| 'half' \| 'precise'` | `'full'` | iOS, Android | How partial ratings are drawn and selected. |
| `filledColor` | `Color \| string` | `'blue'` | iOS, Android | Fill color of selected stars. CSS: `filled-color`. |
| `emptyColor` | `Color \| string` | `'white'` | iOS, Android | Fill color of unselected stars. CSS: `empty-color`. |
| `filledBorderColor` | `Color \| string` | `'blue'` | iOS | Border color of selected stars. CSS: `filled-border-color`. |
| `emptyBorderColor` | `Color \| string` | `'blue'` | iOS | Border color of unselected stars. CSS: `empty-border-color`. |
| `starSize` | `number` | `20` | iOS | Size of each star in points. |
| `starMargin` | `number` | `5` | iOS | Space between stars in points. |
| `updateOnTouch` | `boolean` | `false` | iOS | Lets the user change the rating by touch. Ignored while `indicator` is `true`. |
| `indicator` | `boolean` | `false` | iOS, Android | Makes the rating read-only. |

### Events

| Event | Data | Description |
| --- | --- | --- |
| `valueChange` | `PropertyChangeData` (`value`, `oldValue`) | Standard property-change event, fired when `value` changes, including when the user changes the rating. |

### FillMode

| Member | Value | iOS | Android |
| --- | --- | --- | --- |
| `FillMode.FULL` | `'full'` | Whole stars | Step size `1` |
| `FillMode.HALF` | `'half'` | Half stars | Step size `0.5` |
| `FillMode.PRECISE` | `'precise'` | Exact fractional fill | Step size `0.1` |

```ts
import { FillMode, StarRating } from '@triniwiz/nativescript-star-ratings';
```

## Platform notes

- **iOS**: touch input is disabled unless `updateOnTouch` is `true`. The rating is committed when the touch ends.
- **iOS**: the view sizes itself to the stars whenever `max`, `starSize` or `starMargin` changes, overriding any `width` / `height` you set.
- **Android**: the rating is touch-editable unless `indicator` is `true`. `starSize`, `starMargin`, `updateOnTouch` and the border colors have no effect.
