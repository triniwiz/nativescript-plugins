# @triniwiz/nativescript-webrtc

```bash
npm install @triniwiz/nativescript-webrtc
```

| Platform | Backend |
|---|---|
| Android | `io.github.webrtc-sdk:android` |
| iOS | `WebRTC-SDK` pod |
| Linux, Windows | `webrtc.node` (Node-API, [src-native/desktop](src-native/desktop)) |
| Xbox | `webrtc.node` built against a custom libwebrtc ([src-native/desktop/xbox](src-native/desktop/xbox)) |

## Usage

```ts
import { TNSRTCIceCandidate, TNSRTCMediaDevices, TNSRTCMediaStreamConstraints, TNSRTCPeerConnection, TNSRTCSdpType, TNSRTCSessionDescription, WebRTC } from '@triniwiz/nativescript-webrtc';

await WebRTC.requestPermissions();

const pc = new TNSRTCPeerConnection();
pc.onIceCandidate((candidate) => signaling.send({ candidate: candidate.candidate, sdpMid: candidate.sdpMid, sdpMLineIndex: candidate.sdpMLineIndex }));
pc.onTrack((event) => (remoteView.srcObject = event.streams[0]));

const local = await TNSRTCMediaDevices.getUserMedia(new TNSRTCMediaStreamConstraints(true, true));
localView.mirror = true;
localView.srcObject = local;
local.tracks.forEach((track) => pc.addTrack(track, [local.id]));

const offer = await pc.createOffer({});
await pc.setLocalDescription(offer);
signaling.send({ type: offer.type, sdp: offer.sdp });

// on answer
await pc.setRemoteDescription(new TNSRTCSessionDescription(TNSRTCSdpType.ANSWER, answer.sdp));
// on remote candidate
pc.addIceCandidate(new TNSRTCIceCandidate(c.candidate, c.sdpMid, c.sdpMLineIndex));
```

```xml
<Page xmlns:rtc="@triniwiz/nativescript-webrtc">
  <rtc:WebRTCView id="remoteView" scaling="fill" />
  <rtc:WebRTCView id="localView" />
</Page>
```

Angular: `WebRTCModule` from `@triniwiz/nativescript-webrtc/angular`. Vue: `Vue.use(require('@triniwiz/nativescript-webrtc/vue').default)`.

## Permissions

- **Android**: `CAMERA`, `RECORD_AUDIO`, `INTERNET` and `MODIFY_AUDIO_SETTINGS` are merged from the plugin's manifest.
- **iOS**: the plugin ships default `NSCameraUsageDescription` and `NSMicrophoneUsageDescription`. Override them in your `Info.plist`.
- **Windows**: add the `internetClient`, `internetClientServer` and `privateNetworkClientServer` capabilities, plus `<DeviceCapability Name="webcam"/>` and `<DeviceCapability Name="microphone"/>`, when the app is packaged.
- **Xbox**: add `internetClientServer`, `privateNetworkClientServer` and `<DeviceCapability Name="microphone"/>`.
- **Linux**: no setup needed.

## Desktop

`webrtc.node` is not built by `npm install`. Build it, then rebuild the package:

```bash
cd packages/nativescript-webrtc/src-native/desktop
./build.sh linux                      # -> platforms/linux/lib/<arch>/
./build.sh x86_64-pc-windows-msvc     # -> platforms/windows/x64/   (aarch64-pc-windows-msvc -> arm64/)
LK_CUSTOM_WEBRTC=C:/wx/xbox-x64-release ./build.sh xbox   # -> platforms/xbox/x64/
```

Requirements: Rust (stable) and a C++ toolchain. Linux also needs the glib/gio development headers. Windows uses LiveKit's prebuilt libwebrtc, which is downloaded on the first build. For Xbox, build libwebrtc first as described in [xbox/README.md](src-native/desktop/xbox/README.md).

Views:
- **Linux**: `WebRTCView` is a `GtkPicture`. GTK 4 must already be loaded by the app.
- **Windows and Xbox**: `WebRTCView` is an `Image` backed by a `SurfaceImageSource`.

Desktop-only APIs:
- `TNSRTCVideoSource` (pushes RGBA frames from JS) and `TNSRTCAudioSource` (pushes 16-bit PCM).
- Extra `TNSRTCPeerConnection` members: `addTransceiver`, `getTransceivers`, `getReceivers`, `removeTrack`, `restartIce`, `setConfiguration` and the ICE/signaling state getters.
- Data channel members: `send` (string or `ArrayBuffer`), `bufferedAmount`, and the `on*` handlers.

Limitations:
- There is no camera on Xbox.
- `getDisplayMedia` captures the primary screen only. It is not available on Xbox.
- `getStats`, DTMF and `applyConstraints` are not supported.
- A transceiver's direction can't be changed after it is created.

## License

Apache License Version 2.0
