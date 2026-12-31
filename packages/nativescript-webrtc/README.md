# @triniwiz/nativescript-webrtc

WebRTC for NativeScript on iOS, Android, HarmonyOS, Linux, Windows and Xbox, using the browser's API: `RTCPeerConnection`, `RTCDataChannel`, `MediaStream` and `navigator.mediaDevices`. Code written for the web carries over, and `WebRTCView` takes the place of `<video>`.

```bash
npm install @triniwiz/nativescript-webrtc
```

- [Quick start](#quick-start)
- [Browser globals](#browser-globals)
- [Showing video](#showing-video)
- [API](#api)
  - [`navigator.mediaDevices`](#navigatormediadevices)
  - [`RTCPeerConnection`](#rtcpeerconnection)
  - [`RTCDataChannel`](#rtcdatachannel)
  - [`MediaStream` and `MediaStreamTrack`](#mediastream-and-mediastreamtrack)
  - [`RTCRtpSender`, `RTCRtpReceiver` and `RTCRtpTransceiver`](#rtcrtpsender-rtcrtpreceiver-and-rtcrtptransceiver)
  - [`RTCSessionDescription` and `RTCIceCandidate`](#rtcsessiondescription-and-rtcicecandidate)
- [Differences from browsers](#differences-from-browsers)
- [Platforms](#platforms)
- [Permissions](#permissions)
- [The `TNSRTC*` API](#the-tnsrtc-api)
- [Building the desktop modules](#building-the-desktop-modules)

## Quick start

A call between two devices, with your own signaling channel (a WebSocket, for example) carrying descriptions and candidates:

```ts
import { mediaDevices, RTCPeerConnection } from '@triniwiz/nativescript-webrtc';

const pc = new RTCPeerConnection({
  iceServers: [{ urls: 'stun:stun.l.google.com:19302' }],
});

const local = await mediaDevices.getUserMedia({ audio: true, video: { facingMode: 'user' } });
for (const track of local.getTracks()) pc.addTrack(track, local);
localView.srcObject = local;

pc.ontrack = ({ streams }) => (remoteView.srcObject = streams[0]);
pc.onicecandidate = ({ candidate }) => signaling.send({ candidate });

pc.onnegotiationneeded = async () => {
  await pc.setLocalDescription();
  signaling.send({ description: pc.localDescription });
};

signaling.onmessage = async ({ description, candidate }) => {
  if (description) {
    await pc.setRemoteDescription(description);
    if (description.type === 'offer') {
      await pc.setLocalDescription();
      signaling.send({ description: pc.localDescription });
    }
  } else if (candidate) {
    await pc.addIceCandidate(candidate);
  }
};
```

`localView` and `remoteView` are [`WebRTCView`s](#showing-video). `getUserMedia` asks for camera and microphone access the first time it needs them.

Data channels work as they do in the browser:

```ts
const chat = pc.createDataChannel('chat');
chat.onopen = () => chat.send('hello');
chat.onmessage = (event) => console.log(event.data); // a string, or an ArrayBuffer for binary messages

// on the other peer
pc.ondatachannel = ({ channel }) => {
  channel.onmessage = (event) => console.log(event.data);
};
```

[Huddle](https://github.com/triniwiz/huddle) is a complete app built on this plugin: group calls, chat and screen sharing on every platform.

## Browser globals

Import the polyfill once, at app startup, to install the classes as globals and add `navigator.mediaDevices`:

```ts
import '@triniwiz/nativescript-webrtc/polyfill';

const stream = await navigator.mediaDevices.getUserMedia({ video: true });
const pc = new RTCPeerConnection();
```

This lets libraries written for browsers, which look for `RTCPeerConnection` on the global object, run unchanged. The polyfill defines `RTCPeerConnection`, `RTCSessionDescription`, `RTCIceCandidate`, `RTCDataChannel`, `RTCDataChannelEvent`, `RTCRtpSender`, `RTCRtpReceiver`, `RTCRtpTransceiver`, `RTCTrackEvent`, `RTCPeerConnectionIceEvent`, `RTCPeerConnectionIceErrorEvent`, `RTCStatsReport`, `MediaStream`, `MediaStreamTrack`, `MediaStreamTrackEvent`, `MediaDevices` and `MediaDeviceInfo`. It also defines `Event`, `EventTarget`, `MessageEvent` and `DOMException` where they don't exist yet. With the DOM `lib` in your `tsconfig.json` these globals are already typed.

On iOS, some of those names are classes in Google's WebRTC framework, which NativeScript exposes as globals. After the polyfill they refer to the web classes; the plugin keeps its own references to the native ones.

## Showing video

`WebRTCView` renders a stream or a video track, like a `<video>` element with `autoplay`:

```ts
import { WebRTCView } from '@triniwiz/nativescript-webrtc';

const view = new WebRTCView();
view.srcObject = stream; // a MediaStream or a video MediaStreamTrack; null clears it
view.mirror = true;      // flip horizontally, as for a front camera preview
view.scaling = 'fill';   // 'fit' (letterbox, the default), 'fill' (crop) or 'none'
```

A view showing a stream follows the stream's first video track, so setting `srcObject` from the first `track` event is enough even when the video track arrives second. Audio tracks play through the device's output as soon as they're received; views don't affect audio.

Registering the view:

| Flavor | |
| --- | --- |
| Core (XML) | `<Page xmlns:rtc="@triniwiz/nativescript-webrtc">` then `<rtc:WebRTCView srcObject="{{ stream }}" />` |
| Angular | import `WebRTCModule` from `@triniwiz/nativescript-webrtc/angular` |
| Vue | `app.use(require('@triniwiz/nativescript-webrtc/vue').default)`, then `<WebRTCView :srcObject="stream" />` |
| Others | `registerElement('WebRTCView', () => require('@triniwiz/nativescript-webrtc').WebRTCView)` |

## API

Everything below is exported from `@triniwiz/nativescript-webrtc` and follows the [W3C WebRTC](https://www.w3.org/TR/webrtc/) and [Media Capture](https://www.w3.org/TR/mediacapture-streams/) specifications; MDN's documentation applies. Objects are `EventTarget`s: use `addEventListener` or the `on<event>` properties. Errors are `DOMException`s with the names browsers use (`NotAllowedError`, `InvalidStateError`, and so on). Departures from the specifications are listed in [Differences from browsers](#differences-from-browsers).

### `navigator.mediaDevices`

Exported as `mediaDevices`, and installed on `navigator` by the [polyfill](#browser-globals).

| Method | |
| --- | --- |
| `getUserMedia(constraints)` | Camera and microphone. Requests permission for the kinds asked for. |
| `getDisplayMedia(options?)` | The screen. See [Platforms](#platforms) for what each platform captures. |
| `enumerateDevices()` | `MediaDeviceInfo`s for cameras and microphones. |
| `getSupportedConstraints()` | |

Supported constraints are `deviceId`, `facingMode` (`'user'` or `'environment'`), `width`, `height` and `frameRate`. Each takes a plain value or an object with `exact`, `ideal`, `min` or `max`; the plugin uses the first of those it finds and treats it as a preference. Other constraints are ignored.

```ts
await mediaDevices.getUserMedia({
  audio: { deviceId: microphoneId },
  video: { width: { ideal: 1280 }, height: { ideal: 720 }, facingMode: 'environment' },
});
```

### `RTCPeerConnection`

```ts
new RTCPeerConnection(configuration?)
```

| Configuration | |
| --- | --- |
| `iceServers` | `{ urls, username?, credential? }[]`. STUN and TURN (`turn:`, `turns:`) URLs. |
| `iceTransportPolicy` | `'all'` or `'relay'`. |
| `bundlePolicy` | `'balanced'`, `'max-compat'` or `'max-bundle'`. |
| `iceCandidatePoolSize` | |

| Methods | |
| --- | --- |
| `createOffer(options?)`, `createAnswer()` | `options`: `iceRestart`, `offerToReceiveAudio`, `offerToReceiveVideo`. |
| `setLocalDescription(description?)` | Without a description, creates and applies the offer or answer that the signaling state calls for. |
| `setRemoteDescription(description)` | An offer received in `have-local-offer` rolls the local offer back first, so [perfect negotiation](https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Perfect_negotiation) works. |
| `addIceCandidate(candidate?)` | `null`, or a candidate with an empty `candidate`, marks the end of candidates. |
| `addTrack(track, ...streams)`, `removeTrack(sender)` | |
| `addTransceiver(trackOrKind, init?)`, `getTransceivers()` | `init`: `direction`, `streams`. |
| `getSenders()`, `getReceivers()` | |
| `createDataChannel(label, options?)` | `options`: `ordered`, `maxPacketLifeTime`, `maxRetransmits`, `protocol`, `negotiated`, `id`. |
| `restartIce()` | |
| `getConfiguration()`, `setConfiguration(configuration)` | |
| `getStats(selector?)` | An `RTCStatsReport` (a `Map` keyed by `id`) of the [W3C stats](https://www.w3.org/TR/webrtc-stats/) objects. With a track, only the stats of the sender or receiver that carries it. |
| `close()` | |

Methods that return promises are queued, as in browsers: each one starts after the previous one settles.

| Properties | |
| --- | --- |
| `localDescription`, `remoteDescription` | Plus the `current*` and `pending*` variants. |
| `signalingState`, `connectionState`, `iceConnectionState`, `iceGatheringState` | |
| `canTrickleIceCandidates` | |

| Events | |
| --- | --- |
| `icecandidate` | `event.candidate` is an `RTCIceCandidate`, or `null` once gathering is complete. |
| `track` | `event.track`, `event.streams`, `event.receiver`, `event.transceiver`. Tracks from the same remote stream share one `MediaStream`. |
| `datachannel` | `event.channel`. |
| `negotiationneeded` | Fires when the signaling state is `stable`. |
| `icecandidateerror` | `RTCPeerConnectionIceErrorEvent`: `address`, `port`, `url`, `errorCode`, `errorText`. Fires when a STUN or TURN server can't be reached. |
| `connectionstatechange`, `iceconnectionstatechange`, `icegatheringstatechange`, `signalingstatechange` | |

### `RTCDataChannel`

| | |
| --- | --- |
| Methods | `send(data)` with a string, `ArrayBuffer` or typed array; `close()`. |
| Properties | `label`, `id`, `readyState`, `bufferedAmount`, `bufferedAmountLowThreshold`, `binaryType`, `ordered`, `maxPacketLifeTime`, `maxRetransmits`, `protocol`, `negotiated`. |
| Events | `open`, `message`, `bufferedamountlow`, `closing`, `close`. |

Binary messages arrive as `ArrayBuffer`s. Set `binaryType = 'blob'` to get `Blob`s where a global `Blob` exists.

Use `bufferedAmount` for flow control when sending a lot of data:

```ts
channel.bufferedAmountLowThreshold = 256 * 1024;
channel.onbufferedamountlow = () => sendMore();
```

### `MediaStream` and `MediaStreamTrack`

`MediaStream`: `new MediaStream(tracks?)`, `id`, `active`, `getTracks()`, `getAudioTracks()`, `getVideoTracks()`, `getTrackById(id)`, `addTrack(track)`, `removeTrack(track)`, `clone()`. Remote streams fire `addtrack` when the peer connection adds a track to them.

`MediaStreamTrack`: `id`, `kind`, `label`, `enabled`, `muted`, `readyState`, `contentHint`, `stop()`, `clone()`, `getSettings()`, `getConstraints()`, `applyConstraints(constraints)`, and the `ended` event. A clone shares its original's source but has its own `enabled` and `readyState`; the camera or microphone is released when the last track using it stops.

Muting is done the browser way: set `track.enabled = false` to send silence or black frames without renegotiating, or use `sender.replaceTrack()` to switch cameras.

```ts
const [camera] = (await mediaDevices.getUserMedia({ video: { facingMode: 'environment' } })).getVideoTracks();
const sender = pc.getSenders().find((s) => s.track?.kind === 'video');
await sender.replaceTrack(camera);
```

### `RTCRtpSender`, `RTCRtpReceiver` and `RTCRtpTransceiver`

| | |
| --- | --- |
| `RTCRtpSender` | `track`, `replaceTrack(track \| null)`, `getParameters()`, `setParameters(parameters)` (encodings: `active`, `maxBitrate`, `maxFramerate`, `scaleResolutionDownBy`, `priority`), `getStats()`, and the static `getCapabilities(kind)`. |
| `RTCRtpReceiver` | `track`, `getParameters()`, `getContributingSources()`, `getSynchronizationSources()`, `getStats()`, and the static `getCapabilities(kind)`. |
| `RTCRtpTransceiver` | `mid`, `sender`, `receiver`, `direction`, `currentDirection`, `setCodecPreferences(codecs)`, `stop()`. |

The same sender, receiver or transceiver object is returned each time, so they can be compared or used as `Map` keys.

### `RTCSessionDescription` and `RTCIceCandidate`

Both can be built from the plain objects that `JSON.stringify` produces, which is how they usually travel over signaling. `RTCIceCandidate` also parses the candidate line into `foundation`, `component`, `priority`, `address`, `protocol`, `port`, `type`, `tcpType`, `relatedAddress`, `relatedPort` and `usernameFragment`.

## Differences from browsers

| | |
| --- | --- |
| `RTCDataChannel` | `binaryType` defaults to `'arraybuffer'`. `send()` doesn't accept a `Blob`. The `error` event never fires; failures surface as `close`. |
| Track events | `mute` and `unmute` never fire. `ended` fires on Linux, Windows and Xbox when a device goes away. |
| DTMF | `RTCRtpSender.dtmf` is `null`. |
| Certificates | `RTCPeerConnection.generateCertificate()` doesn't exist; each connection generates its own. |
| Transports | `transport`, `rtcpTransport` and `sctp` are `null`. |
| `iceServers` | A configuration with no ICE servers uses Google's public STUN servers. |
| Transceiver direction | Can't be changed after the transceiver is created on HarmonyOS, Linux, Windows and Xbox. |
| `replaceTrack(null)` | On Linux, Windows and Xbox the sender switches to a track with no source, so nothing is sent; `sender.track` reads `null`. |
| `clone()` | Remote tracks throw `NotSupportedError` on Android, Linux, Windows and Xbox, and all tracks do on HarmonyOS. |

## Platforms

| Platform | Backend |
|---|---|
| Android | `io.github.webrtc-sdk:android` |
| iOS | `WebRTC` Swift package ([webrtc-sdk/Specs](https://github.com/webrtc-sdk/Specs)) |
| HarmonyOS | [`@ohos/webrtc`](https://ohpm.openharmony.cn/#/en/detail/@ohos%2Fwebrtc) from ohpm |
| Linux, Windows | `webrtc.node` (Node-API, [src-native/desktop](src-native/desktop)) |
| Xbox | `webrtc.node` built against a custom libwebrtc ([src-native/desktop/xbox](src-native/desktop/xbox)) |

Windows, Xbox and Linux (VA-API, GTK 4.14 or later) decode and draw H.264 video on the GPU, and decode in software when the GPU cannot take the stream.

Remote video is normally held back for a moment to even out the network. For live video such as game streaming, call `setZeroPlayoutDelay(true)` before the first connection to show each frame as soon as it is decoded. It returns `false` on HarmonyOS, where the delay can't be changed.

| `getDisplayMedia` | |
| --- | --- |
| Android | The whole screen through `MediaProjection`. Android asks the user each time, and from Android 10 the app must be running a foreground service of type `mediaProjection`. |
| iOS | The app's own screen, through ReplayKit. |
| HarmonyOS | The screen, through the system's screen capture. HarmonyOS asks the user each time; if they decline, the track stays live but has no picture. |
| Linux, Windows | The primary screen. |
| Xbox | Not available. |

There is no camera on Xbox.

### HarmonyOS

`@ohos/webrtc` needs HarmonyOS 5.0.3 (API 15). Set it in `App_Resources/HarmonyOS/build-profile.json5`:

```json5
"compatibleSdkVersion": "5.0.3(15)",
```

H.264 is available on devices with a hardware codec for it. VP8, VP9 and AV1 also work in software.

## Permissions

`getUserMedia` requests camera and microphone access when needed and rejects with `NotAllowedError` if the user declines. The app must still declare them:

- **Android**: `CAMERA`, `RECORD_AUDIO`, `INTERNET` and `MODIFY_AUDIO_SETTINGS` are merged from the plugin's manifest.
- **iOS**: the plugin ships default `NSCameraUsageDescription` and `NSMicrophoneUsageDescription` strings. Override them in your `Info.plist`.
- **HarmonyOS**: list the permissions in `App_Resources/HarmonyOS/entry/src/main/module.json5`. The camera and microphone each need a `reason` from the app's strings:

  ```json5
  "requestPermissions": [
    { "name": "ohos.permission.INTERNET" },
    { "name": "ohos.permission.MICROPHONE", "reason": "$string:microphone_reason", "usedScene": { "abilities": ["EntryAbility"], "when": "inuse" } },
    { "name": "ohos.permission.CAMERA", "reason": "$string:camera_reason", "usedScene": { "abilities": ["EntryAbility"], "when": "inuse" } }
  ]
  ```
- **Windows**: add the `internetClient`, `internetClientServer` and `privateNetworkClientServer` capabilities, plus `<DeviceCapability Name="webcam"/>` and `<DeviceCapability Name="microphone"/>`, when the app is packaged.
- **Xbox**: add `internetClientServer`, `privateNetworkClientServer` and `<DeviceCapability Name="microphone"/>`.
- **Linux**: no setup needed.

## The `TNSRTC*` API

The web API is built on the plugin's own `TNSRTC*` classes (`TNSRTCPeerConnection`, `TNSRTCMediaDevices`, and so on), which are still exported. They give access to the native objects through `ios`, `android` and `instance`, and add a few desktop-only tools:

- `TNSRTCVideoSource` pushes RGBA frames from JavaScript into a video track; `TNSRTCAudioSource` pushes 16-bit PCM.
- `TNSRTCVideoFrameReader` receives a video track's frames as RGBA.

`toMediaStreamTrack()` and `toTNSRTCMediaStreamTrack()` convert tracks between the two APIs:

```ts
import { toMediaStreamTrack, toTNSRTCMediaStreamTrack, TNSRTCVideoFrameReader, TNSRTCVideoSource } from '@triniwiz/nativescript-webrtc';

const source = new TNSRTCVideoSource(640, 480);
pc.addTrack(toMediaStreamTrack(source.createTrack('canvas')), stream);
source.pushRgba(pixels, 640, 480);

const reader = new TNSRTCVideoFrameReader(toTNSRTCMediaStreamTrack(remoteVideoTrack));
reader.onFrame(({ width, height, data }) => draw(data, width, height));
```

On HarmonyOS, `WebRTCView` is an `XComponent`, and `TNSRTCVideoSource`, `TNSRTCAudioSource` and `TNSRTCVideoFrameReader` aren't available. On Linux, it is a `GtkPicture`, and GTK 4 must already be loaded by the app. On Windows and Xbox it is an `Image` backed by a `SurfaceImageSource`.

## Building the desktop modules

The package ships prebuilt `webrtc.node` modules for Linux x64/arm64 (glibc 2.28+, needs glib/gio, which every GTK desktop has), Windows x64/arm64 (no runtime dependencies beyond the OS) and Xbox x64.

To rebuild them:

```bash
cd packages/nativescript-webrtc/src-native/desktop
./build.sh linux-portable             # -> platforms/linux/lib/<arch>/, glibc 2.28 (podman or docker)
./build.sh linux                      # -> platforms/linux/lib/<arch>/, against the host glibc
./build.sh x86_64-pc-windows-msvc     # -> platforms/windows/x64/   (aarch64-pc-windows-msvc -> arm64/)
LK_CUSTOM_WEBRTC=C:/wx/xbox-x64-release ./build.sh xbox   # -> platforms/xbox/x64/
```

Requirements: Rust (stable) and a C++ toolchain. Linux needs clang 21+ and the glib/gio and libva development headers (without libva the module decodes in software only); `linux-portable` instead needs the `ns-linux-portable` image from the Linux runtime. Windows uses LiveKit's prebuilt libwebrtc, which is downloaded on the first build; keep the checkout path short or enable long paths, since its headers nest deeply. For Xbox, build libwebrtc first as described in [xbox/README.md](src-native/desktop/xbox/README.md).

The tests in [src-native/desktop/\_\_test\_\_](src-native/desktop/__test__) run the desktop layer and the web API in Node against a local build; each file lists its commands.

## License

Apache License Version 2.0
