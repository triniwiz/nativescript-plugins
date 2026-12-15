---
title: WebRTC
description: The browser WebRTC API (RTCPeerConnection, RTCDataChannel, MediaStream, getUserMedia) on iOS, Android, Windows, Xbox and Linux.
---

# WebRTC

<PluginHeader />

WebRTC with the browser's API: `RTCPeerConnection`, `RTCDataChannel`, `MediaStream`, `MediaStreamTrack` and `navigator.mediaDevices`, plus a `WebRTCView` that replaces `<video>`. Code written for the web carries over. It is built on Google's libwebrtc: the `io.github.webrtc-sdk:android` `150.7871.10` package on Android, the `WebRTC` Swift package from [webrtc-sdk/Specs](https://github.com/webrtc-sdk/Specs) `150.7871.09` on iOS, and a bundled Node-API module (`webrtc.node`) on Linux, Windows and Xbox.

[Huddle](https://github.com/triniwiz/huddle) is a complete app built on this plugin, with group calls, chat and screen sharing on every platform.

## Installation

```bash
npm install @triniwiz/nativescript-webrtc
```

`getUserMedia` asks for camera and microphone access the first time it needs them and rejects with a `NotAllowedError` `DOMException` if the user declines. The app must still declare that it uses them:

| Platform | Setup |
| --- | --- |
| Android | None. The plugin's manifest adds `CAMERA`, `RECORD_AUDIO`, `MODIFY_AUDIO_SETTINGS`, `INTERNET` and `ACCESS_NETWORK_STATE`, and declares the camera as an optional feature. |
| iOS | The plugin ships default `NSCameraUsageDescription` and `NSMicrophoneUsageDescription` strings. Override them in `App_Resources/iOS/Info.plist` with your own wording. The WebRTC framework is added as a Swift package by the plugin's `nativescript.config.ts`. |
| Windows | Add the capabilities below to the app's package manifest when the app is packaged. |
| Xbox | Add `internetClientServer`, `privateNetworkClientServer` and the `microphone` device capability. |
| Linux | None. `WebRTCView` is a `GtkPicture`, so GTK 4 must already be loaded by the app. |

Windows package manifest capabilities:

```xml
<Capabilities>
  <Capability Name="internetClient" />
  <Capability Name="internetClientServer" />
  <Capability Name="privateNetworkClientServer" />
  <DeviceCapability Name="webcam" />
  <DeviceCapability Name="microphone" />
</Capabilities>
```

The package ships prebuilt `webrtc.node` modules for Linux x64/arm64 (glibc 2.28 or later, with glib/gio), Windows x64/arm64 and Xbox x64. Instructions for rebuilding them are in the package's [README](https://github.com/triniwiz/nativescript-plugins/tree/main/packages/nativescript-webrtc#building-the-desktop-modules).

## Usage

### A call

A call between two devices. The descriptions and candidates travel over your own signaling channel, for example a WebSocket. This example takes any object with `send` and `onmessage`:

```ts
import { mediaDevices, RTCPeerConnection, WebRTCView } from '@triniwiz/nativescript-webrtc';
import type { RTCIceCandidateInit, RTCSessionDescriptionInit } from '@triniwiz/nativescript-webrtc';

interface SignalMessage {
  description?: RTCSessionDescriptionInit;
  candidate?: RTCIceCandidateInit | null;
}

interface Signaling {
  send(message: SignalMessage): void;
  onmessage: ((message: SignalMessage) => void) | null;
}

export async function startCall(signaling: Signaling, localView: WebRTCView, remoteView: WebRTCView) {
  const pc = new RTCPeerConnection({
    iceServers: [{ urls: 'stun:stun.l.google.com:19302' }],
  });

  const local = await mediaDevices.getUserMedia({ audio: true, video: { facingMode: 'user' } });
  for (const track of local.getTracks()) {
    pc.addTrack(track, local);
  }
  localView.mirror = true;
  localView.srcObject = local;

  pc.ontrack = ({ streams }) => {
    remoteView.srcObject = streams[0];
  };

  pc.onicecandidate = ({ candidate }) => {
    signaling.send({ candidate: candidate ? candidate.toJSON() : null });
  };

  pc.onnegotiationneeded = async () => {
    await pc.setLocalDescription();
    signaling.send({ description: pc.localDescription?.toJSON() });
  };

  signaling.onmessage = async ({ description, candidate }) => {
    if (description) {
      await pc.setRemoteDescription(description);
      if (description.type === 'offer') {
        await pc.setLocalDescription();
        signaling.send({ description: pc.localDescription?.toJSON() });
      }
    } else if (candidate !== undefined) {
      await pc.addIceCandidate(candidate);
    }
  };

  return pc;
}
```

`setLocalDescription()` with no argument creates whichever offer or answer the signaling state calls for. An offer that arrives while the connection is in `have-local-offer` rolls the local offer back first, so [perfect negotiation](https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Perfect_negotiation) works.

### Data channels

```ts
const chat = pc.createDataChannel('chat');
chat.onopen = () => chat.send('hello');
chat.onmessage = (event) => console.log(event.data);

pc.ondatachannel = ({ channel }) => {
  channel.onmessage = (event) => console.log(event.data);
};
```

Text messages arrive as strings and binary messages as `ArrayBuffer`s. For flow control with large transfers, use `bufferedAmount`:

```ts
chat.bufferedAmountLowThreshold = 256 * 1024;
chat.onbufferedamountlow = () => sendNextChunk();
```

### Browser globals

To run libraries written for browsers, which look for `RTCPeerConnection` and `navigator.mediaDevices` on the global object, import the polyfill once at app startup:

```ts
import '@triniwiz/nativescript-webrtc/polyfill';

const stream = await navigator.mediaDevices.getUserMedia({ video: true });
const pc = new RTCPeerConnection();
```

The polyfill defines `RTCPeerConnection`, `RTCSessionDescription`, `RTCIceCandidate`, `RTCDataChannel`, `RTCDataChannelEvent`, `RTCRtpSender`, `RTCRtpReceiver`, `RTCRtpTransceiver`, `RTCTrackEvent`, `RTCPeerConnectionIceEvent`, `RTCPeerConnectionIceErrorEvent`, `RTCStatsReport`, `MediaStream`, `MediaStreamTrack`, `MediaStreamTrackEvent`, `MediaDevices` and `MediaDeviceInfo` as globals and adds `navigator.mediaDevices`. It also defines `Event`, `EventTarget`, `MessageEvent` and `DOMException` if they don't exist yet. Add the DOM `lib` to your `tsconfig.json` to get types for the globals.

::: info iOS
On iOS, some of those names are already globals: they are the WebRTC framework's Objective-C classes (`RTCPeerConnection`, `RTCDataChannel`, and so on), which NativeScript exposes. After the polyfill they refer to the web classes; the plugin keeps its own references to the native ones.
:::

### Showing video

`WebRTCView` renders a `MediaStream` or a video `MediaStreamTrack`, like a `<video autoplay>` element. A view showing a stream follows the stream's first video track, so setting `srcObject` from the first `track` event is enough even if the video track arrives second. Audio plays through the device's output as soon as it is received; views don't affect audio.

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
  xmlns:rtc="@triniwiz/nativescript-webrtc">
  <GridLayout rows="*, *">
    <rtc:WebRTCView row="0" srcObject="{{ remoteStream }}" scaling="fill" />
    <rtc:WebRTCView row="1" srcObject="{{ localStream }}" mirror="true" />
  </GridLayout>
</Page>
```

::: code-group

```ts [Angular]
import { Component, NO_ERRORS_SCHEMA } from '@angular/core';
import { WebRTCModule } from '@triniwiz/nativescript-webrtc/angular';
import type { MediaStream } from '@triniwiz/nativescript-webrtc';

@Component({
  selector: 'app-call',
  imports: [WebRTCModule],
  schemas: [NO_ERRORS_SCHEMA],
  template: `
    <GridLayout rows="*, *">
      <WebRTCView row="0" [srcObject]="remoteStream" scaling="fill"></WebRTCView>
      <WebRTCView row="1" [srcObject]="localStream" [mirror]="true"></WebRTCView>
    </GridLayout>
  `,
})
export class CallComponent {
  localStream: MediaStream | null = null;
  remoteStream: MediaStream | null = null;
}
```

```ts [Vue 3]
import { createApp, registerElement } from 'nativescript-vue';
import { WebRTCView } from '@triniwiz/nativescript-webrtc';
import Home from './components/Home.vue';

registerElement('WebRTCView', () => WebRTCView);

createApp(Home).start();
```

```ts [Vue 2]
import Vue from 'nativescript-vue';
import WebRTCPlugin from '@triniwiz/nativescript-webrtc/vue';

Vue.use(WebRTCPlugin);
```

:::

`WebRTCModule` can also go in an `NgModule`'s `imports`. In Vue templates, use `<WebRTCView :srcObject="stream" scaling="fill" />`. Other flavors can register the element themselves with `registerElement('WebRTCView', () => WebRTCView)`.

## API

Everything is exported from `@triniwiz/nativescript-webrtc` and follows the [W3C WebRTC](https://www.w3.org/TR/webrtc/) and [Media Capture and Streams](https://www.w3.org/TR/mediacapture-streams/) specifications, so MDN's documentation applies. Departures are listed under [Differences from browsers](#differences-from-browsers).

All objects that emit events are `EventTarget`s: use `addEventListener` or the `on<event>` properties. Errors are `DOMException`s with the names browsers use (`NotAllowedError`, `InvalidStateError`, `OperationError`, and so on). The spec's TypeScript types (`RTCConfiguration`, `RTCSessionDescriptionInit`, `RTCIceCandidateInit`, `MediaStreamConstraints`, ...) are exported as well.

### mediaDevices

The `MediaDevices` instance. The polyfill installs it as `navigator.mediaDevices`.

| Method | Returns | Description |
| --- | --- | --- |
| `getUserMedia(constraints)` | `Promise<MediaStream>` | Camera and/or microphone. Requests permission for the kinds asked for. At least one of `audio` and `video` is required. |
| `getDisplayMedia(options?)` | `Promise<MediaStream>` | Screen capture. `video` defaults to `true`. See [Platform notes](#platform-notes) for what each platform captures. |
| `enumerateDevices()` | `Promise<MediaDeviceInfo[]>` | Cameras and microphones, each with `deviceId`, `groupId`, `kind` and `label`. |
| `getSupportedConstraints()` | `MediaTrackSupportedConstraints` | `{ deviceId, facingMode, width, height, frameRate }`, all `true`. |

The constraints that take effect are `deviceId`, `facingMode` (`'user'` or `'environment'`), `width`, `height` and `frameRate`. Each accepts a plain value or an object with `exact`, `ideal`, `max` or `min`; the plugin takes the first of those that is set, in that order, and treats it as a preference rather than a requirement. Other constraints are ignored.

```ts
const stream = await mediaDevices.getUserMedia({
  audio: { deviceId: microphoneId },
  video: { width: { ideal: 1280 }, height: { ideal: 720 }, facingMode: 'environment' },
});
```

### RTCPeerConnection

```ts
new RTCPeerConnection(configuration?: RTCConfiguration)
```

| Configuration | Type | Description |
| --- | --- | --- |
| `iceServers` | `RTCIceServer[]` | `{ urls, username?, credential? }`. STUN and TURN (`turn:`, `turns:`) URLs. With none, Google's public STUN servers are used. |
| `iceTransportPolicy` | `'all' \| 'relay'` | Default `'all'`. |
| `bundlePolicy` | `'balanced' \| 'max-compat' \| 'max-bundle'` | Default `'balanced'`. |
| `rtcpMuxPolicy` | `'require'` | |
| `iceCandidatePoolSize` | `number` | Default `0`. |

The connection always uses Unified Plan.

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `createOffer(options?)` | `Promise<RTCSessionDescription>` | `options`: `iceRestart`, `offerToReceiveAudio`, `offerToReceiveVideo`. |
| `createAnswer()` | `Promise<RTCSessionDescription>` | Only in `have-remote-offer` or `have-local-pranswer`. |
| `setLocalDescription(description?)` | `Promise<void>` | Without a description (or without `sdp`), creates and applies the offer or answer the signaling state calls for. |
| `setRemoteDescription(description)` | `Promise<void>` | Rolls back a pending local offer when an offer arrives in `have-local-offer`. |
| `addIceCandidate(candidate?)` | `Promise<void>` | `null`, or a candidate with an empty `candidate`, marks the end of candidates. Requires a remote description. |
| `addTrack(track, ...streams)` | `RTCRtpSender` | |
| `removeTrack(sender)` | `void` | |
| `addTransceiver(trackOrKind, init?)` | `RTCRtpTransceiver` | `init`: `direction` (default `'sendrecv'`), `streams`. |
| `getTransceivers()` | `RTCRtpTransceiver[]` | |
| `getSenders()`, `getReceivers()` | `RTCRtpSender[]`, `RTCRtpReceiver[]` | |
| `createDataChannel(label, options?)` | `RTCDataChannel` | `options`: `ordered`, `maxPacketLifeTime`, `maxRetransmits`, `protocol`, `negotiated`, `id`. |
| `getStats(selector?)` | `Promise<RTCStatsReport>` | A `Map` of [W3C stats](https://www.w3.org/TR/webrtc-stats/) objects keyed by `id`. With a track, only the stats of the sender or receiver that carries it. |
| `restartIce()` | `void` | |
| `getConfiguration()` | `RTCConfiguration` | |
| `setConfiguration(configuration)` | `void` | `bundlePolicy` and `rtcpMuxPolicy` can't change. |
| `close()` | `void` | Ends remote tracks. |

Methods that return promises are queued as in browsers: each starts after the previous one settles.

#### Properties

| Property | Type |
| --- | --- |
| `localDescription`, `remoteDescription` | `RTCSessionDescription \| null` |
| `currentLocalDescription`, `pendingLocalDescription`, `currentRemoteDescription`, `pendingRemoteDescription` | `RTCSessionDescription \| null` |
| `signalingState` | `RTCSignalingState` |
| `connectionState` | `RTCPeerConnectionState` |
| `iceConnectionState` | `RTCIceConnectionState` |
| `iceGatheringState` | `RTCIceGatheringState` |
| `canTrickleIceCandidates` | `boolean \| null` |
| `sctp` | `null` |

#### Events

| Event | Event type | Description |
| --- | --- | --- |
| `icecandidate` | `RTCPeerConnectionIceEvent` | `event.candidate` is an `RTCIceCandidate`, or `null` once gathering is complete. |
| `icecandidateerror` | `RTCPeerConnectionIceErrorEvent` | A STUN or TURN server couldn't be reached: `event.address`, `event.port`, `event.url`, `event.errorCode`, `event.errorText`. Available since the release after 1.2.1. |
| `track` | `RTCTrackEvent` | `event.track`, `event.streams`, `event.receiver`, `event.transceiver`. Tracks from the same remote stream share one `MediaStream`. |
| `datachannel` | `RTCDataChannelEvent` | `event.channel`, a channel the remote peer opened. |
| `negotiationneeded` | `Event` | Fires only while the signaling state is `stable`. |
| `connectionstatechange` | `Event` | |
| `iceconnectionstatechange` | `Event` | |
| `icegatheringstatechange` | `Event` | |
| `signalingstatechange` | `Event` | |

### RTCDataChannel

Created with `pc.createDataChannel()` or received in the `datachannel` event.

| Member | Description |
| --- | --- |
| `send(data)` | Sends a string, `ArrayBuffer` or typed array. Throws `InvalidStateError` unless the channel is `open`. |
| `close()` | Closes the channel. |
| `label`, `id`, `protocol` | Channel identity. |
| `readyState` | `'connecting'`, `'open'`, `'closing'` or `'closed'`. |
| `bufferedAmount` | Bytes queued but not yet sent. |
| `bufferedAmountLowThreshold` | Threshold for `bufferedamountlow`. |
| `binaryType` | `'arraybuffer'` (default) or `'blob'`, which needs a global `Blob`. |
| `ordered`, `maxPacketLifeTime`, `maxRetransmits`, `negotiated` | The options the channel was created with. |

Events: `open`, `message` (a `MessageEvent` with `data`), `bufferedamountlow`, `closing`, `close`.

### MediaStream

| Member | Description |
| --- | --- |
| `new MediaStream(streamOrTracks?)` | A stream of existing tracks. |
| `id`, `active` | |
| `getTracks()`, `getAudioTracks()`, `getVideoTracks()` | |
| `getTrackById(id)` | |
| `addTrack(track)`, `removeTrack(track)` | |
| `clone()` | Clones every track. |

Remote streams fire `addtrack` (a `MediaStreamTrackEvent`) when the peer connection adds a track to them.

### MediaStreamTrack

Tracks come from `mediaDevices` and `RTCPeerConnection`; the class can't be constructed directly.

| Member | Description |
| --- | --- |
| `id`, `kind`, `label` | `kind` is `'audio'` or `'video'`. |
| `enabled` | Set to `false` to send silence or black frames without renegotiating. |
| `muted` | |
| `readyState` | `'live'` or `'ended'`. |
| `contentHint` | |
| `stop()` | Ends the track. The camera or microphone is released when the last track using it stops. |
| `clone()` | A track that shares the source but has its own `enabled` and `readyState`. |
| `getSettings()` | `deviceId`, `groupId`, `width`, `height`, `frameRate`, `aspectRatio`, `facingMode`, `displaySurface`, where known. |
| `getConstraints()` | The constraints the track was created or last updated with. |
| `applyConstraints(constraints)` | `Promise<void>`. Same constraint handling as `getUserMedia`. |
| `getCapabilities()` | Always `{}`. |

Event: `ended`.

To switch cameras, replace the sender's track:

```ts
const [camera] = (await mediaDevices.getUserMedia({ video: { facingMode: 'environment' } })).getVideoTracks();
const sender = pc.getSenders().find((s) => s.track?.kind === 'video');
await sender?.replaceTrack(camera);
```

### RTCRtpSender, RTCRtpReceiver, RTCRtpTransceiver

| Class | Members |
| --- | --- |
| `RTCRtpSender` | `track`, `replaceTrack(track \| null)`, `getParameters()`, `setParameters(parameters)` (encodings: `active`, `maxBitrate`, `maxFramerate`, `scaleResolutionDownBy`, `priority`; call `getParameters()` first), `getStats()`, static `getCapabilities(kind)`. |
| `RTCRtpReceiver` | `track`, `getParameters()`, `getContributingSources()`, `getSynchronizationSources()`, `getStats()`, static `getCapabilities(kind)`. |
| `RTCRtpTransceiver` | `mid`, `sender`, `receiver`, `direction`, `currentDirection`, `setCodecPreferences(codecs)` (an empty list restores the default order), `stop()`. |

The same sender, receiver or transceiver object is returned each time, so they can be compared or used as `Map` keys.

### RTCSessionDescription and RTCIceCandidate

Both can be constructed from the plain objects `JSON.stringify` produces, which is how they usually travel over signaling, and both have `toJSON()`.

- `RTCSessionDescription`: `type` (`'offer'`, `'pranswer'`, `'answer'` or `'rollback'`) and `sdp`.
- `RTCIceCandidate`: `candidate`, `sdpMid`, `sdpMLineIndex`, plus fields parsed from the candidate line: `foundation`, `component`, `priority`, `address`, `protocol`, `port`, `type`, `tcpType`, `relatedAddress`, `relatedPort` and `usernameFragment`.

### WebRTCView

A NativeScript `View`.

| Property | Type | Description |
| --- | --- | --- |
| `srcObject` | `MediaStream \| MediaStreamTrack \| null` | What to show. A stream shows its first video track; `null` clears the view. Also accepts `TNSRTCMediaStream`/`TNSRTCMediaStreamTrack` objects. |
| `mirror` | `boolean` | Flip horizontally, as for a front-camera preview. In XML, `mirror="false"` is read as `false`. |
| `scaling` | `'fit' \| 'fill' \| 'none'` | Default `'fit'`, which letterboxes; `'fill'` crops. See `TNSRTCScaling`. |
| `videoWidth`, `videoHeight` | `number` | Linux, Windows and Xbox only. Size of the current frame. |

`stream` and `videoTrack` are older setters for native/`TNSRTC*` objects; use `srcObject`.

### The TNSRTC* layer

The web classes are built on the plugin's own `TNSRTC*` classes (`TNSRTCPeerConnection`, `TNSRTCMediaDevices`, `TNSRTCMediaStream`, `TNSRTCDataChannel`, and so on), which are also exported. They expose the native objects through `ios`, `android` and `instance`. Convert tracks between the two layers with `toMediaStreamTrack(tnsTrack)` and `toTNSRTCMediaStreamTrack(track)`.

On Linux, Windows and Xbox, three extra classes let JavaScript produce and consume raw media:

| Class | Members |
| --- | --- |
| `TNSRTCVideoSource` | `new TNSRTCVideoSource(width, height, isScreencast = false)`, `createTrack(label?)`, `pushRgba(pixels, width, height)` with RGBA `Uint8Array`/`Uint8ClampedArray` pixels. |
| `TNSRTCAudioSource` | `new TNSRTCAudioSource(sampleRate = 48000, channels = 1)`, `createTrack(label?)`, `pushPcm(samples)` with 16-bit `Int16Array` PCM. |
| `TNSRTCVideoFrameReader` | `new TNSRTCVideoFrameReader(track?)`, `track`, `videoWidth`, `videoHeight`, `onFrame(callback)`, `dispose()`. The callback gets `{ width, height, data, frameId }`; `data` is RGBA and reused between frames, so copy it to keep it. |

```ts
import { toMediaStreamTrack, toTNSRTCMediaStreamTrack, TNSRTCVideoFrameReader, TNSRTCVideoSource } from '@triniwiz/nativescript-webrtc';

const source = new TNSRTCVideoSource(640, 480);
pc.addTrack(toMediaStreamTrack(source.createTrack('canvas')), stream);
source.pushRgba(pixels, 640, 480);

const reader = new TNSRTCVideoFrameReader(toTNSRTCMediaStreamTrack(remoteVideoTrack));
reader.onFrame(({ width, height, data }) => draw(data, width, height));
```

### Legacy WebRTC class

The `WebRTC` class (`connect`, `makeOffer`, `createAnswerForOfferReceived`, `handleAnswerReceived`, `addIceCandidate`, `dataChannelCreate`, `dataChannelSend`, `getUserMedia(quality)`, `switchCamera`, `toggleMic`, ...) and its enums (`Quality`, `SignalingState`, `IceConnectionState`, `WebRTCSdpType`, ...) are still exported for apps written against earlier versions. New code should use `RTCPeerConnection`.

## Differences from browsers

| Area | Difference |
| --- | --- |
| `RTCDataChannel` | `binaryType` defaults to `'arraybuffer'`. `send()` doesn't accept a `Blob`. The `error` event never fires. |
| Track events | `mute` and `unmute` never fire. `ended` fires on Linux, Windows and Xbox when a device goes away. |
| DTMF | `RTCRtpSender.dtmf` is `null`. |
| Certificates | `RTCPeerConnection.generateCertificate()` doesn't exist; each connection generates its own. |
| Transports | `transport`, `rtcpTransport` and `sctp` are `null`. |
| `iceServers` | A configuration with no ICE servers uses Google's public STUN servers. |
| Transceiver direction | Can't be changed after the transceiver is created on Linux, Windows and Xbox (throws `NotSupportedError`). |
| `replaceTrack(null)` | On Linux, Windows and Xbox the sender switches to a track with no source, so nothing is sent; `sender.track` reads `null`. |
| `clone()` | Cloning a remote track throws `NotSupportedError` on Android, Linux, Windows and Xbox. |

## Platform notes

| Platform | Backend | `getDisplayMedia` |
| --- | --- | --- |
| Android | `io.github.webrtc-sdk:android` | The whole screen through `MediaProjection`. Android asks the user each time. From Android 10 the app must already be running a foreground service of type `mediaProjection`; the plugin doesn't provide one. |
| iOS | `WebRTC` Swift package | The app's own screen, through ReplayKit. |
| Linux | `webrtc.node` | The primary screen. |
| Windows | `webrtc.node` | The primary screen. |
| Xbox | `webrtc.node`, built against a custom libwebrtc | Not available. There is no camera on Xbox either. |

- On Linux, Windows and Xbox, `scaling: 'none'` behaves like `'fit'`. On Windows and Xbox, `WebRTCView` is a XAML `Image` backed by a `SurfaceImageSource`; on Linux it is a `GtkPicture`.
- On Windows, the plugin shows the system's camera/microphone consent prompt before capture starts, since Media Foundation otherwise fails with access denied while the user hasn't decided.
