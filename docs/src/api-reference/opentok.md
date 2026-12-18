---
title: OpenTok
description: Vonage Video (OpenTok) sessions, publishers and subscribers for iOS and Android.
---

# OpenTok

<PluginHeader />

Wraps the Vonage Video API (formerly TokBox OpenTok) client SDKs: `OTXCFramework` `~> 2.28.2` on iOS (CocoaPods) and `com.opentok.android:opentok-android-sdk` `2.20.1` on Android. You connect to a session, publish your camera and microphone, and subscribe to other participants' streams.

## Installation

```bash
npm install @triniwiz/nativescript-opentok
```

You need a Vonage Video API key, a session ID and a token for each client. Generate them with a Vonage server SDK; don't ship your API secret in the app.

### iOS

The Podfile sets `platform :ios, '13.0'`, so your app's deployment target must be 13.0 or later. Add usage descriptions to `App_Resources/iOS/Info.plist`:

```xml
<key>NSCameraUsageDescription</key>
<string>Video calls</string>
<key>NSMicrophoneUsageDescription</key>
<string>Voice and video calls</string>
```

### Android

The plugin's manifest adds the `CAMERA`, `RECORD_AUDIO`, `INTERNET`, `WAKE_LOCK` and `MODIFY_AUDIO_SETTINGS` permissions, and declares `android.hardware.camera` and `android.hardware.camera.autofocus` as optional features.

The plugin doesn't request runtime permissions. Ask for camera and microphone access before you create a publisher, for example with `@nativescript-community/perms`:

```ts
import { request } from '@nativescript-community/perms';

await request({ camera: {}, microphone: {} });
```

## Usage

The publisher and subscriber views are NativeScript `View`s that you add to a layout from code.

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd" loaded="onLoaded">
  <GridLayout rows="*, *">
    <GridLayout id="publisher" row="0" />
    <GridLayout id="subscribers" row="1" />
  </GridLayout>
</Page>
```

```ts
import { EventData, GridLayout, Page } from '@nativescript/core';
import { TNSPublisher, TNSScaleStyle, TNSSession, TNSStream, TNSSubscriber } from '@triniwiz/nativescript-opentok';

const apiKey = 'YOUR_API_KEY';
const sessionId = 'YOUR_SESSION_ID';
const token = 'YOUR_TOKEN';

let session: TNSSession;

export function onLoaded(args: EventData) {
  const page = args.object as Page;
  const publisherContainer = page.getViewById<GridLayout>('publisher');
  const subscriberContainer = page.getViewById<GridLayout>('subscribers');

  session = TNSSession.initSession(apiKey, sessionId);

  session.on('connected', () => {
    const publisher = TNSPublisher.initPublisher('Me');
    publisher.scale = TNSScaleStyle.Fill;
    publisherContainer.addChild(publisher.view);
    session.publish(publisher);
  });

  session.on('streamReceived', (event: any) => {
    const stream: TNSStream = event.stream;
    const subscriber = TNSSubscriber.initSubscriber(stream);
    subscriberContainer.addChild(subscriber.view);
    session.subscribe(subscriber);
  });

  session.on('error', (event: any) => {
    console.error(event.error.message);
  });

  session.connect(token);
}
```

`streamReceived` fires for other participants' streams. To see your own published stream through the server (a loopback test), subscribe to the stream from the publisher's `streamCreated` event instead.

Event data is on the event object: `event.object` is the session, publisher or subscriber that emitted it (also available as `event.session`, `event.publisher` or `event.subscriber`), alongside fields such as `event.stream` and `event.error`.

## API

### TNSSession

An `Observable`.

| Member | Returns | Description |
| --- | --- | --- |
| `TNSSession.initSession(apiKey, sessionId, settings?)` | `TNSSession` | Static. Creates a session. Doesn't connect. |
| `sessionId` | `string` | The session ID. |
| `capabilities` | `TNSSessionCapabilities` | What the connected client is allowed to do. |
| `connect(token)` | `void` | Connects with a client token. Listen for `connected` or `error`. |
| `disconnect()` | `void` | Disconnects. |
| `publish(publisher)` | `void` | Publishes a `TNSPublisher`'s stream. Call after `connected`. |
| `unpublish(publisher)` | `void` | Stops publishing. |
| `subscribe(subscriber)` | `void` | Starts receiving a `TNSSubscriber`'s stream. |
| `unsubscribe(subscriber)` | `void` | Stops receiving. |
| `forceMuteAll(excludedStreams)` | `void` | Mutes the audio of every stream except `excludedStreams` (`TNSStream[]`). Needs a moderator token. |
| `forceMuteStream(stream)` | `void` | Mutes one stream's audio. Needs a moderator token. |
| `ios`, `android` | `any` | The native `OTSession` / `com.opentok.android.Session`. |

#### Session events

Every event carries `session`.

| Event | Extra data | Description |
| --- | --- | --- |
| `connected` | | The client connected. |
| `disconnected` | | The client disconnected. |
| `error` | `error: { message, native }` | The session failed. |
| `streamReceived` | `stream: TNSStream` | Another client started publishing. |
| `streamDropped` | `stream: TNSStream` | Another client stopped publishing. |
| `connectionCreated` | `connection: TNSConnection` | Another client connected. |
| `connectionDestroyed` | `connection: TNSConnection` | Another client disconnected. |
| `reconnecting` | | The connection dropped and the SDK is reconnecting. |
| `reconnected` | | The connection was restored. |
| `archiveStarted` | `archiveId`, `name` | Recording of the session started. |
| `archiveStopped` | `archiveId` | Recording stopped. |
| `muteForced` | | A moderator muted the session. |
| `signalReceived` | `type`, `string`, `connection` | A signal arrived. Also emitted as `receivedSignal`, the name older iOS versions used. |

Errors from `connect`, `disconnect`, `forceMuteAll` and `forceMuteStream` that the iOS SDK reports immediately are emitted as the same `error` event.

#### TNSSessionSettings

| Property | Type | Description |
| --- | --- | --- |
| `apiURL` | `string` | Custom API server URL. |
| `connectionEventsSuppressed` | `boolean` | Don't emit `connectionCreated`/`connectionDestroyed`, for large sessions. |
| `proxyURL` | `string` | Proxy server URL. |
| `ipWhitelist` | `boolean` | Turns on the Vonage IP allow-list feature for the session. |
| `iceConfig` | `TNSSessionICEConfig` | Deprecated, not used. |

All properties are optional.

### TNSPublisher

An `Observable` that captures and publishes the camera and microphone.

| Member | Type | Description |
| --- | --- | --- |
| `TNSPublisher.initPublisher(name?, resolution?, fps?)` | `TNSPublisher` | Static. `resolution` defaults to `TNSCameraCaptureResolution.Medium`, `fps` to `TNSCameraCaptureFrameRate.FPS15`. |
| `view` | `TNSPublisherView` | The camera preview, a `View` to add to a layout. |
| `scale` | `TNSScaleStyle` | How video fills the view. |
| `publishVideo` | `boolean` | Send video. |
| `publishAudio` | `boolean` | Send audio. |
| `cycleCamera()` | `void` | Switches between the front and back cameras. |
| `ios`, `android` | `any` | The native `OTPublisher` / `com.opentok.android.Publisher`. |

| Event | Data | Description |
| --- | --- | --- |
| `streamCreated` | `publisher`, `stream: TNSStream` | The stream is being published. |
| `streamDestroyed` | `publisher`, `stream: TNSStream` | Publishing stopped. |
| `error` | `publisher`, `error: { message, native }` | The publisher failed. |
| `muteForced` | `publisher` | A moderator muted this publisher. |

### TNSSubscriber

An `Observable` that plays a remote stream.

| Member | Type | Description |
| --- | --- | --- |
| `TNSSubscriber.initSubscriber(stream)` | `TNSSubscriber` | Static. Creates a subscriber for a `TNSStream`. Pass it to `session.subscribe()`. |
| `view` | `TNSSubscriberView` | The remote video, a `View` to add to a layout. |
| `scale` | `TNSScaleStyle` | How video fills the view. |
| `subscribeToVideo` | `boolean` | Receive video. |
| `subscribeToAudio` | `boolean` | Receive audio. |
| `ios`, `android` | `any` | The native `OTSubscriber` / `com.opentok.android.Subscriber`. |

Every event carries `subscriber`.

| Event | Extra data | Description |
| --- | --- | --- |
| `connected` | | Connected to the stream. |
| `disconnected` | | Lost the stream. |
| `reconnected` | | Reconnected to the stream. |
| `error` | `error: { message, native }` | The subscriber failed. |
| `videoDataReceived` | | A video frame arrived. |
| `videoEnabled` | `reason: TNSSubscriberVideoEventReason` | Video resumed. |
| `videoDisabled` | `reason: TNSSubscriberVideoEventReason` | Video stopped. |
| `videoDisableWarning` | | Quality is low enough that video may be disabled. |
| `videoDisableWarningLifted` | | Quality recovered. |

### TNSStream

| Property | Type |
| --- | --- |
| `streamId` | `string` |
| `name` | `string` |
| `hasAudio`, `hasVideo` | `boolean` |
| `videoDimensions` | `{ width: number; height: number }` |
| `videoType` | `TNSStreamVideoType` |
| `creationTime` | `Date` |
| `connection` | `TNSConnection` |
| `session` | `TNSSession` |
| `ios`, `android` | `any` |

### TNSConnection

| Property | Type | Description |
| --- | --- | --- |
| `connectionId` | `string` | |
| `creationTime` | `Date` | |
| `data` | `string` | The data set on the token. |
| `ios`, `android` | `any` | |

### TNSSessionCapabilities

| Property | Type |
| --- | --- |
| `canPublish` | `boolean` |
| `canSubscribe` | `boolean` |
| `canForceMute` | `boolean` |

### Enums

| Enum | Values |
| --- | --- |
| `TNSCameraCaptureResolution` | `Low = 'low'`, `Medium = 'medium'`, `High = 'high'` |
| `TNSCameraCaptureFrameRate` | `FPS30 = 30`, `FPS15 = 15`, `FPS7 = 7`, `FPS1 = 1` |
| `TNSScaleStyle` | `Fit = 'fit'`, `Fill = 'fill'` |
| `TNSStreamVideoType` | `Camera = 'camera'`, `Screen = 'screen'`, `Custom = 'custom'` |
| `TNSSubscriberVideoEventReason` | `PublisherPropertyChanged`, `SubscriberPropertyChanged`, `QualityChanged`, `CodecNotSupported` |

## Platform notes

::: info
The consistent `signalReceived` name, `event.object`, the error payloads, `proxyURL`/`ipWhitelist` on both platforms and the `FPS7` frame rate on Android apply since the release after 1.0.0.
:::

- There is no API for sending signals.
- Stream property changes (a remote stream's `hasAudio`, `hasVideo`, dimensions or video type) don't emit events. Read the `TNSStream` properties when you need them.
- Screen sharing and custom video capturers aren't exposed; use `ios`/`android` to reach the native SDK for anything not wrapped here.
