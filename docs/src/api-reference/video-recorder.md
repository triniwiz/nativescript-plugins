---
title: Video Recorder
description: Record video with the system camera UI and get back a file path.
---

# Video Recorder

<PluginHeader />

Records a video with the platform's own camera UI and resolves with the path of the recorded file. On iOS it presents `UIImagePickerController` in video mode; on Android it starts a `MediaStore.ACTION_VIDEO_CAPTURE` intent, which opens the device's camera app.

## Installation

```bash
npm install @triniwiz/nativescript-videorecorder
```

### iOS

Add usage descriptions to `App_Resources/iOS/Info.plist`. The photo library key is only needed when you use `saveToGallery`.

```xml
<key>NSCameraUsageDescription</key>
<string>Record videos</string>
<key>NSMicrophoneUsageDescription</key>
<string>Record audio with your videos</string>
<key>NSPhotoLibraryAddUsageDescription</key>
<string>Save recorded videos to your library</string>
```

### Android

The plugin's manifest adds the `CAMERA`, `RECORD_AUDIO`, `READ_EXTERNAL_STORAGE` and `WRITE_EXTERNAL_STORAGE` permissions and a `FileProvider` with its own authority (`${applicationId}.nsc.videorecorder.provider`), used to hand the output file to the camera app. It doesn't clash with providers declared by your app or other plugins.

## Usage

```ts
import { VideoRecorder, CameraPosition, VideoFormat } from '@triniwiz/nativescript-videorecorder';

if (VideoRecorder.isAvailable()) {
  const recorder = new VideoRecorder({
    hd: true,
    duration: 30,
    format: VideoFormat.MP4,
    position: CameraPosition.BACK,
    saveToGallery: false,
  });

  try {
    const { file } = await recorder.record();
    console.log('Recorded to', file);
  } catch (err) {
    console.log(err.event); // 'denied', 'cancelled' or 'failed'
  }
}
```

`record()` asks for camera and microphone permission first, then opens the recorder.

## API

### VideoRecorder

```ts
new VideoRecorder(options?: Options)
```

| Member | Returns | Description |
| --- | --- | --- |
| `options` | `Options` | The options in use. Change them between recordings, e.g. `recorder.options.position = 'front'`. |
| `record(options?)` | `Promise<RecordResult>` | Requests permissions, then opens the recorder. Passing `options` here is deprecated; they are merged into `recorder.options`. |
| `requestPermissions(explanation?)` | `Promise<void>` | Requests camera and microphone access. Rejects if either is refused. `explanation` is not used. |
| `hasCameraPermission()` | `boolean` | Whether camera access is granted. |
| `hasAudioPermission()` | `boolean` | Whether microphone access is granted. |
| `hasStoragePermission()` | `boolean` | iOS: whether photo library access is authorized. Android: whether external storage access is granted (always `true` on API 29+). |
| `requestStoragePermission(explanation?)` | `Promise<void>` | iOS: requests photo library access. Android: requests storage permission below API 29, resolves immediately otherwise. Rejects if the permission is refused. |
| `VideoRecorder.isAvailable()` | `boolean` | Static. Whether the device has a camera. `false` on the iOS Simulator. |

`record()` rejects with an object whose `event` is:

| `event` | When |
| --- | --- |
| `'denied'` | Camera or microphone permission was refused. |
| `'cancelled'` | The user closed the recorder without saving a video. |
| `'failed'` | The recorder couldn't start or returned an error. On Android, external storage must be mounted. |

On iOS, errors from the MP4 export or from saving to the library reject with the error's description string instead.

### Options

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `hd` | `boolean` | `false` | High quality. iOS: `UIImagePickerControllerQualityType.TypeHigh` instead of `TypeLow`. Android: `EXTRA_VIDEO_QUALITY` `1` instead of `0`. |
| `duration` | `number` | `0` | Maximum length in seconds. `0` means no limit. |
| `size` | `number` | `0` | Android only. Maximum file size in MB. `0` means no limit. |
| `saveToGallery` | `boolean` | `false` | Also save the video to the device's photo library / gallery. |
| `format` | `VideoFormatType` | `'default'` | iOS only. `'mp4'` re-encodes the recording to MP4 with `AVAssetExportSession`. |
| `position` | `CameraPositionType` | `'none'` | Camera to start with: `'front'`, `'back'`, or `'none'` for the system default. |
| `explanation` | `string` | | Not used. |
| `modalPresentationStyle` | `number` | `UIModalPresentationStyle.CurrentContext` | iOS only. Presentation style of the picker. |

### RecordResult

| Property | Type | Description |
| --- | --- | --- |
| `file` | `string` | Path of the recorded video. |

### Enums

| Enum | Values |
| --- | --- |
| `CameraPosition` | `FRONT = 'front'`, `BACK = 'back'`, `NONE = 'none'` |
| `VideoFormat` | `DEFAULT = 'default'`, `MP4 = 'mp4'` |

`CameraPositionType` (`'front' | 'back' | 'none'`) and `VideoFormatType` (`'default' | 'mp4'`) are the matching string types.

## Platform notes

::: info
The dedicated `FileProvider` authority, Photos-based saving on iOS and the permission behavior described here apply since the release after 4.0.2.
:::

### iOS

- Without `format: 'mp4'`, `file` is the QuickTime (`.MOV`) file the picker wrote to a temporary directory. Copy it somewhere permanent if you need to keep it.
- With `format: 'mp4'`, the video is exported to `Documents/VID_<timestamp>.mp4` and the temporary recording is deleted.
- With `saveToGallery`, the video is also added to the photo library through the Photos framework, and `file` is still the local file path.

### Android

- The camera app that handles the intent decides what is recorded. `position`, `hd`, `duration` and `size` are passed as intent extras, and some camera apps ignore them, the camera-facing hint in particular.
- The video is written to `NSVID_<timestamp>.mp4` in the app's external files directory (`getExternalFilesDir(null)`).
- With `saveToGallery`, the file goes to the app's external `DCIM/Camera` folder and is then copied into the shared `DCIM` collection through `MediaStore`. Below API 29 this requires storage permission, which `record()` requests; if it is refused, the video is still recorded but not added to the gallery.
- `format` has no effect.
