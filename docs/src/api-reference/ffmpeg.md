---
title: FFmpeg
description: Run FFmpeg commands and read media information with FFmpegKit.
---

# FFmpeg

<PluginHeader />

Runs FFmpeg commands and FFprobe media queries on the device. The plugin bundles [FFmpegKit](https://github.com/arthenica/ffmpeg-kit) 6.0 in its `full-gpl` variant: `ffmpeg-kit-full-gpl-6.0-2.LTS.aar` on Android and the `ffmpegkit`/`libav*` 6.0 xcframeworks on iOS.

::: info Licensing
The `full-gpl` build includes GPL-licensed libraries (x264, x265 and others), so an app that ships this plugin is subject to the GPL. FFmpegKit itself is no longer maintained upstream; the plugin ships its own copy of the binaries.
:::

## Installation

```bash
npm install @triniwiz/nativescript-ffmpeg
```

No extra setup is needed. The iOS frameworks support iOS 11 and later and link `Accelerate`, `CoreMotion`, `CoreVideo`, `VideoToolbox`, `GameController`, `bz2`, `c++`, `iconv` and `z` through the plugin's `build.xcconfig`.

## Usage

### Run a command

```ts
import { FFmpeg } from '@triniwiz/nativescript-ffmpeg';
import { knownFolders, path } from '@nativescript/core';

const input = path.join(knownFolders.currentApp().path, 'assets/input.mp4');
const output = path.join(knownFolders.documents().path, 'output.mp4');

const session = await FFmpeg.execute(
  `-y -i "${input}" -r 15 -c:v mpeg4 "${output}"`,
  (stats) => console.log(`time ${stats.time} ms, speed ${stats.speed}x`),
  (log) => console.log(log.message)
);

if (session.returnCode.isSuccess) {
  console.log('Done in', session.duration, 'ms');
} else if (session.returnCode.isCancel) {
  console.log('Cancelled');
} else {
  console.error('Failed', session.returnCode.value, session.failStackTrace);
}
```

The promise resolves when the command finishes, whether it succeeded or not. Check `session.returnCode`.

Use `executeWithArguments` to avoid quoting problems with paths that contain spaces:

```ts
const session = await FFmpeg.executeWithArguments(['-y', '-i', input, '-c:v', 'mpeg4', output]);
```

### Read media information

```ts
const info = await FFmpeg.getMediaInformation(output);

console.log(info.format, info.duration, info.bitrate);
for (const stream of info.streams) {
  console.log(stream.type, stream.codec, stream.width, stream.height);
}
```

### Global callbacks

```ts
import { FFmpeg, LogLevel } from '@triniwiz/nativescript-ffmpeg';

FFmpeg.setLogLevel(LogLevel.AV_LOG_WARNING);
FFmpeg.enableLogCallback((log) => console.log(log.message));
FFmpeg.enableStatisticsCallback((stats) => console.log(stats.videoFrameNumber));
```

## API

### FFmpeg

All members are static.

| Method | Returns | Description |
| --- | --- | --- |
| `execute(command, statisticsCallback?, logCallback?)` | `Promise<TNSSession>` | Runs an FFmpeg command line asynchronously. The callbacks receive `TNSStatistics` and `TNSLog` for this session. |
| `executeWithArguments(args, statisticsCallback?, logCallback?)` | `Promise<TNSSession>` | Same, with the arguments as an array. |
| `cancel()` | `void` | Cancels running FFmpeg sessions. |
| `getMediaInformation(file, sessionCallback?, logCallback?, timeout = 10000)` | `Promise<TNSMediaInformation>` | Runs FFprobe on `file` (a path or URL). `sessionCallback` receives the FFprobe `TNSSession` when it finishes and `logCallback` receives `TNSLog`s. `timeout` is in milliseconds. Rejects if no media information could be read. |
| `getFFmpegVersion()` | `string` | The bundled FFmpeg version. |
| `getPlatform()` | `string` | `ios-<arch>` or `android-<abi>`. |
| `getExternalLibraries()` | `string[]` | External libraries compiled into the build, e.g. `x264`. |
| `getLogLevel()` | `LogLevel` | Current log level. |
| `setLogLevel(level)` | `void` | Sets the FFmpeg log level. |
| `disableLogs()` | `void` | Sets the log level to `AV_LOG_QUIET`. |
| `enableRedirection()`, `disableRedirection()` | `void` | Turns FFmpegKit's redirection of FFmpeg output to callbacks and the console on or off. |
| `enableLogCallback(callback?)` | `void` | Sets a global log callback, called with a `TNSLog` for every session. Call without a callback to remove it. |
| `enableStatisticsCallback(callback?)` | `void` | Sets a global statistics callback, called with `TNSStatistics`. Call without a callback to remove it. |
| `disableStatistics()` | `void` | Removes the global statistics callback. |
| `getLastReceivedStatistics()` | `TNSStatistics \| undefined` | Statistics last received by the most recent FFmpeg session. |
| `getLastReturnCode()` | `TNSReturnCode \| undefined` | Return code of the most recent session. |
| `getLastCommandOutput()` | `string` | Output of the most recent session, or `''`. |
| `setFontDirectory(path, mapping?)` | `void` | Registers a font directory for filters such as `drawtext` and `subtitles`. `mapping` maps font names to the names to use instead. |
| `setFontconfigConfigurationPath(path)` | `number` | Sets the fontconfig configuration directory. |
| `resetStatistics()` | `void` | No-op, kept for compatibility. |

### TNSSession

Returned by `execute` and `executeWithArguments`.

| Member | Type | Description |
| --- | --- | --- |
| `sessionId` | `number` | Session id. |
| `command` | `string` | The command line. |
| `arguments` | `string[]` | The parsed arguments. |
| `state` | `TNSSessionState` | `'created'`, `'running'`, `'failed'` or `'completed'`. |
| `returnCode` | `TNSReturnCode` | Result of the command. |
| `failStackTrace` | `string` | Stack trace if the session failed to run. |
| `output` | `string` | Session output. |
| `createTime`, `startTime`, `endTime` | `Date` | Timestamps. |
| `duration` | `number` | Run time in milliseconds. |
| `logs` | `TNSLog[]` | Logs received so far. |
| `allLogs` | `TNSLog[]` | All logs, waiting for any still in transit. |
| `allLogsWithTimeout(ms)` | `TNSLog[]` | All logs, waiting at most `ms`. |
| `logsAsString` | `string` | Logs received so far, joined into one string. |
| `allLogsAsString` | `string` | All logs joined into one string, waiting for any still in transit. |
| `allLogsAsStringWithTimeout(ms)` | `string` | Same, waiting at most `ms`. |
| `logRedirectionStrategy` | `TNSLogRedirectionStrategy` | How this session's logs are redirected. |
| `isFFmpeg`, `isFFprobe` | `boolean` | Session kind. |
| `thereAreAsynchronousMessagesInTransmit` | `boolean` | Whether logs or statistics are still being delivered. |
| `cancel()` | `void` | Cancels this session. |
| `addLog(log)` | `void` | Appends a log entry. |
| `startRunning()` | `void` | Marks the session as running. No-op on Android. |
| `native`, `ios`, `android` | `any` | The native session. |

### TNSLog

| Property | Type |
| --- | --- |
| `sessionId` | `number` |
| `logLevel` | `LogLevel` |
| `message` | `string` |

### TNSStatistics

| Property | Type | Description |
| --- | --- | --- |
| `sessionId` | `number` | |
| `time` | `number` | Position in the output, in milliseconds. |
| `size` | `number` | Output size so far, in bytes. |
| `bitrate` | `number` | Output bitrate, in kbit/s. |
| `speed` | `number` | Processing speed relative to real time. |
| `videoFps` | `number` | Frames encoded per second. |
| `videoFrameNumber` | `number` | Frames encoded so far. |
| `videoQuality` | `number` | Encoder quality value. |

### TNSReturnCode

| Property | Type | Description |
| --- | --- | --- |
| `value` | `number` | Exit code. `0` is success, `255` is cancel. |
| `isSuccess` | `boolean` | |
| `isCancel` | `boolean` | |
| `isError` | `boolean` | |

### TNSMediaInformation

| Property | Type |
| --- | --- |
| `fileName` | `string` |
| `format` | `string` |
| `duration` | `string` |
| `startTime` | `string` |
| `bitrate` | `string` |
| `tags` | `{ [key: string]: any }` |
| `streams` | `TNSMediaStream[]` |

### TNSMediaStream

| Property | Type |
| --- | --- |
| `id` | `number` (stream index) |
| `type` | `string` (`'video'`, `'audio'`, ...) |
| `codec`, `fullCodec` | `string` |
| `format` | `string` |
| `width`, `height` | `number` |
| `bitrate` | `string` |
| `sampleRate`, `sampleFormat`, `channelLayout` | `string` |
| `sampleAspectRatio`, `displayAspectRatio` | `string` |
| `averageFrameRate`, `realFrameRate` | `string` |
| `timeBase`, `codecTimeBase` | `string` |

All result classes also expose `native`, plus `ios` or `android` for the platform object.

### Enums

`LogLevel`: `AV_LOG_QUIET` (-8), `AV_LOG_PANIC` (0), `AV_LOG_FATAL` (8), `AV_LOG_ERROR` (16), `AV_LOG_WARNING` (24), `AV_LOG_INFO` (32), `AV_LOG_VERBOSE` (40), `AV_LOG_DEBUG` (48), `AV_LOG_TRACE` (56).

`TNSLogRedirectionStrategy`: `AlwaysPrintLogs`, `PrintLogsWhenNoCallbacksDefined`, `PrintLogsWhenGlobalCallbackNotDefined`, `PrintLogsWhenSessionCallbackNotDefined`, `NeverPrintLogs`.

`TNSSessionState`: `Created`, `Running`, `Failed`, `Completed`.

## Platform notes

::: warning Version 2.0.1 on Android
In 2.0.1, `execute`, `executeWithArguments`, `getMediaInformation` and `TNSMediaStream.fullCodec` fail on Android because they call FFmpegKit 4.x APIs. This is fixed since the next release, which also fixes `TNSSession.arguments` and `enableStatisticsCallback()` without a callback on iOS, returns JavaScript `Date`s on Android, makes `getLastCommandOutput()` return the session output, and implements `setFontDirectory` and `setFontconfigConfigurationPath`.
:::

- Input and output paths must be readable/writable by the app, e.g. under `knownFolders.documents()` or `knownFolders.temp()`. Write outputs there rather than next to the app's own files (`knownFolders.currentApp()`), which are read-only on iOS.
