---
title: YouTube Player
description: An embedded YouTube player view with playback controls and player events.
---

# YouTube Player

<PluginHeader />

An embedded YouTube player. It loads the [YouTube IFrame Player API](https://developers.google.com/youtube/iframe_api_reference) in a `WKWebView` on iOS and an `android.webkit.WebView` on Android, and bridges player commands and events to NativeScript. No API key or YouTube SDK is needed.

## Installation

```bash
npm install @triniwiz/nativescript-youtubeplayer
```

The plugin's Android manifest adds the `READ_CLIPBOARD` and `WRITE_CLIPBOARD` permissions. Your app also needs the `INTERNET` permission (included in the default NativeScript template). On iOS, no setup is required.

## Usage

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:yt="@triniwiz/nativescript-youtubeplayer">
  <GridLayout rows="240, auto">
    <yt:YoutubePlayer id="player"
                      videoId="{{ videoId }}"
                      autoPlay="true"
                      controls="true"
                      ready="{{ onReady }}"
                      stateChange="{{ onStateChange }}"
                      currentTime="{{ onCurrentTime }}"
                      error="{{ onError }}" />
    <Button row="1" text="Fullscreen" tap="{{ toggleFullScreen }}" />
  </GridLayout>
</Page>
```

```ts
import { EventData, Observable, Page } from '@nativescript/core';
import { YoutubePlayer, YoutubePlayerState, YoutubePlayerCurrentTimeEvent, YoutubePlayerErrorEvent, YoutubePlayerStateChangeEvent } from '@triniwiz/nativescript-youtubeplayer';

export class PlayerViewModel extends Observable {
  videoId = 'M7lc1UVf-VE';

  onReady(args: EventData) {
    const player = args.object as YoutubePlayer;
    player.setVolume(50);
  }

  onStateChange(args: YoutubePlayerStateChangeEvent) {
    if (args.state === YoutubePlayerState.Ended) {
      console.log('finished');
    }
  }

  onCurrentTime(args: YoutubePlayerCurrentTimeEvent) {
    console.log('at', args.currentTime, 'of', (args.object as YoutubePlayer).duration);
  }

  onError(args: YoutubePlayerErrorEvent) {
    console.log('player error', args.code, args.error);
  }

  toggleFullScreen(args: EventData) {
    const page = (args.object as any).page as Page;
    page.getViewById<YoutubePlayer>('player').toggleFullScreen();
  }
}
```

Change the video by setting `videoId`, or by calling `playById()` once the player is ready.

### Frameworks

::: code-group

```ts [Angular]
import { NgModule } from '@angular/core';
import { YoutubePlayerModule } from '@triniwiz/nativescript-youtubeplayer/angular';

@NgModule({
  imports: [YoutubePlayerModule],
})
export class VideoModule {}
```

```html [Angular template]
<YoutubePlayer height="240" [videoId]="videoId" autoPlay="true" (stateChange)="onStateChange($event)"></YoutubePlayer>
```

```ts [Vue 2]
import Vue from 'nativescript-vue';
import YoutubePlayer from '@triniwiz/nativescript-youtubeplayer/vue';

Vue.use(YoutubePlayer);
```

```html [Vue 2 template]
<YoutubePlayer height="240" :videoId="videoId" autoPlay="true" @stateChange="onStateChange" />
```

```tsx [React]
import * as React from 'react';
import '@triniwiz/nativescript-youtubeplayer/react';

export function Video() {
  return <youtubePlayer height={240} videoId="M7lc1UVf-VE" autoPlay={true} />;
}
```

```svelte [Svelte]
<script>
  import '@triniwiz/nativescript-youtubeplayer/svelte';
</script>

<youtubePlayer height="240" videoId="M7lc1UVf-VE" autoPlay="true" on:stateChange={(e) => console.log(e.state)} />
```

:::

The Vue binding is a NativeScript-Vue 2 plugin (`Vue.registerElement('YoutubePlayer', ...)`). On NativeScript-Vue 3, register `YoutubePlayer` from `@triniwiz/nativescript-youtubeplayer` yourself, see [Registering a view yourself](/guide/frameworks#registering-a-view-yourself).

The React typings for `youtubePlayer` only declare the base view attributes. Player properties such as `videoId` work at runtime but are not typed.

## API

### YoutubePlayer

Extends `View`. CSS type name: `YoutubePlayer`.

#### Properties

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `videoId` | `string` | — | YouTube video ID. Changing it loads and plays the new video (on Android, only after `ready`). |
| `autoPlay` | `boolean` | `false` | Player var `autoplay`. |
| `controls` | `boolean` | `true` | Player var `controls`. |
| `loop` | `boolean` | `false` | Player var `loop`. The video is also passed as its own `playlist`, which YouTube requires for a single video to loop. |
| `playsInLine` | `boolean` | `true` | Player var `playsinline`. |
| `showFullScreenToggle` | `boolean` | `true` | Player var `fs`. On Android this also controls whether the web view can enter fullscreen. |
| `showRelatedVideos` | `boolean` | `true` | Player var `rel`. |
| `showYoutubeLogo` | `boolean` | `true` | Sets player var `modestbranding` to `1` when `false`. YouTube has deprecated this parameter and may ignore it. |
| `duration` | `number` | | Read-only. Video length in whole seconds, available once playback starts. |
| `state` | `YoutubePlayerState` | | Read-only. Last reported player state. |
| `isFullScreen` | `boolean` | | Read-only. Whether the player is in fullscreen. |

All properties except `videoId` are player vars. They're read once, when the native view is created.

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `play()` | `void` | Play the current video. |
| `pause()` | `void` | Pause. |
| `stop()` | `void` | Stop and cancel loading. |
| `playById(id: string)` | `void` | Load and play a video by ID. |
| `playByUrl(url: string)` | `void` | Load and play a video by media content URL. |
| `cueVideoById(id: string, start?: number, end?: number)` | `void` | Cue a video without playing it. `start` / `end` are in seconds. |
| `cueVideoByUrl(url: string, start?: number, end?: number)` | `void` | Cue a video by URL. |
| `seekTo(seconds: number)` | `void` | Seek, allowing a request to the server for unbuffered content. |
| `startSeeking()` | `void` | Stop `currentTime` updates while you scrub. |
| `next()` | `void` | Next video in a playlist. |
| `previous()` | `void` | Previous video in a playlist. |
| `mute()` | `void` | Mute. |
| `unmute()` | `void` | Unmute. |
| `setVolume(value: number)` | `void` | Volume from `0` to `100`. |
| `toggleFullScreen()` | `void` | Enter or leave fullscreen. |
| `destroy()` | `void` | Destroy the IFrame player. Called automatically when the native view is disposed. |

All commands are forwarded to the IFrame API as JavaScript, so they do nothing until the `ready` event has fired.

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `apiReady` | `EventData` | The IFrame API script loaded and the player was created. |
| `ready` | `EventData` | The player is ready to accept commands. |
| `stateChange` | `YoutubePlayerStateChangeEvent` (`state`) | The player state changed. |
| `currentTime` | `YoutubePlayerCurrentTimeEvent` (`currentTime`) | Sent every 500 ms while playing, with the position in whole seconds. |
| `error` | `YoutubePlayerErrorEvent` (`error`, `code`) | A player error. `code` is the IFrame API code (see `YoutubePlayerInternalErrors`). `error` is the matching `YoutubePlayerErrors` message, or `undefined` for unknown codes. |
| `playBackQuality` | `YoutubePlayerPlaybackQualityEvent` (`quality`) | Playback quality changed. |
| `playbackRate` | `YoutubePlayerPlaybackRateChangeEvent` (`rate`) | Playback rate changed. |
| `fullScreen` | `YoutubePlayerFullScreenEvent` (`fullscreen`) | Fullscreen entered or exited. |

The static event-name fields are `YoutubePlayer.onReadyEvent`, `onApiReadyEvent`, `onStateChangeEvent`, `onCurrentTimeEvent`, `onErrorEvent`, `onPlayBackQualityEvent`, `onPlaybackRateChangeEvent` and `onFullScreenEvent`.

### YoutubePlayerState

| Member | Value |
| --- | --- |
| `Unstarted` | `-1` |
| `Ended` | `0` |
| `Playing` | `1` |
| `Paused` | `2` |
| `Buffering` | `3` |
| `Cued` | `5` |

### YoutubePlayerInternalErrors

IFrame API error codes, as delivered in the `error` event.

| Member | Value |
| --- | --- |
| `InvalidParamErrorCode` | `2` |
| `HTML5ErrorCode` | `5` |
| `VideoNotFoundErrorCode` | `100` |
| `NotEmbeddableErrorCode` | `101` |
| `CannotFindVideoErrorCode` | `105` |
| `SameAsNotEmbeddableErrorCode` | `150` |

### YoutubePlayerErrors

Human-readable messages, delivered as `error` in the `error` event: `InvalidParam` (code 2), `HTML5Error` (5), `VideoNotFound` (100, 105) and `NotEmbeddable` (101, 150).

## Platform notes

- iOS detects fullscreen through window visibility notifications. Android listens for the page's fullscreen change events.
- On Android, fullscreen video is attached to the activity's content view, and the activity orientation is unlocked while it is shown. The original orientation is restored on exit.
- On Android, web contents debugging is turned on automatically for debuggable builds.
- Videos whose owners disable embedding fail with error `101` or `150`.
- `toggleFullScreen()` asks the page to enter fullscreen from script. Without a user gesture, the web view may refuse. The player's own fullscreen button always works when `showFullScreenToggle` is on.
