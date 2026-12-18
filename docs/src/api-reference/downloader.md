---
title: Downloader
description: Download files to disk with progress, pause, resume and cancel on iOS and Android.
---

# Downloader

<PluginHeader />

A download manager that saves files straight to disk and reports progress. On iOS it uses a background `URLSession` download task; on Android it uses the bundled [Fetch2](https://github.com/tonyofrancis/Fetch) library over OkHttp 3.14.9, with up to 10 concurrent downloads.

## Installation

```bash
npm install @triniwiz/nativescript-downloader
```

No platform setup is required for downloads into app folders such as `knownFolders.documents()` or `knownFolders.temp()`. If you download from a plain `http://` URL, allow cleartext traffic (`NSAppTransportSecurity` on iOS, `android:usesCleartextTraffic="true"` on Android).

## Usage

```ts
import { knownFolders } from '@nativescript/core';
import { Downloader, DownloadEventData, ProgressEventData } from '@triniwiz/nativescript-downloader';

const downloader = new Downloader();

const id = downloader.createDownload({
  url: 'https://example.com/files/report.pdf',
  path: knownFolders.documents().path,
  fileName: 'report.pdf',
  headers: { Authorization: 'Bearer YOUR_TOKEN' },
});

downloader
  .start(id, (progress: ProgressEventData) => {
    console.log(`${progress.value}% (${progress.currentSize} of ${progress.totalSize} bytes)`);
  })
  .then((result: DownloadEventData) => {
    console.log('saved to', result.path);
  })
  .catch((error) => {
    console.error(error.message);
  });
```

Creating a download only queues it; nothing is transferred until you call `start()`. The promise returned by `start()` resolves when the file has been written and rejects on failure.

### Pause, resume and cancel

```ts
downloader.pause(id);
downloader.resume(id);
downloader.cancel(id);
```

### Timeouts

The request timeout defaults to 60 seconds. Change it before creating any downloads:

```ts
import { Downloader } from '@triniwiz/nativescript-downloader';

Downloader.setTimeout(120);
```

## API

### Downloader

| Member | Returns | Description |
| --- | --- | --- |
| `static setTimeout(timeout: number)` | `void` | Sets the read/write (Android) or request/resource (iOS) timeout in seconds. Default `60`. |
| `createDownload(options: DownloadOptions)` | `string` | Queues a download and returns its ID. Throws `Url missing` if `options.url` is not set. |
| `start(id: string, progress?: (data: ProgressEventData) => void)` | `Promise<DownloadEventData>` | Starts the download. `progress` is called as data arrives. Rejects with `DownloadEventError`, or with `Download ID not found.` for an unknown ID. |
| `pause(id: string)` | `void` | Pauses a running download. |
| `resume(id: string)` | `void` | Resumes a paused download. |
| `cancel(id: string)` | `void` | Cancels a download. The pending `start()` promise rejects with message `cancelled`. |
| `getStatus(id: string)` | `StatusCode` | Current status. Unknown IDs return `StatusCode.PENDING`. |
| `getPath(id: string)` | `string \| null` | Destination of the download as a `file://` URL, or `null` for an unknown ID. |

### DownloadOptions

| Property | Type | Description |
| --- | --- | --- |
| `url` | `string` | File URL. Required. |
| `query` | `object \| string` | Query parameters appended to `url`. Object keys and values are URL-encoded; a string is used as a ready-made query string. |
| `headers` | `Record<string, string>` | Request headers. |
| `path` | `string` | Destination folder. Defaults to the app's temp folder. |
| `fileName` | `string` | Destination file name. Defaults to a random UUID with no extension. |

The query is joined with `?`, or with `&` when `url` already has a query string.

```ts
downloader.createDownload({
  url: 'https://example.com/export',
  query: { format: 'csv', range: '30d' },
  fileName: 'export.csv',
});
```

### ProgressEventData

| Property | Type | Description |
| --- | --- | --- |
| `value` | `number` | Percent complete, `0` to `100`. On Android this is `-1` when the server does not send a content length. |
| `currentSize` | `number` | Bytes downloaded so far. |
| `totalSize` | `number` | Total bytes expected. |
| `speed` | `number` | Download speed in bytes per second. |

### DownloadEventData

Resolved by `start()`.

| Property | Type | Description |
| --- | --- | --- |
| `status` | `string` | `StatusCode.COMPLETED`. |
| `path` | `string` | Location of the saved file, as a `file://` URL. |
| `message` | `string` | `null` on iOS; not set on Android. |

### DownloadEventError

Rejected by `start()`.

| Property | Type | Description |
| --- | --- | --- |
| `status` | `string` | `StatusCode.ERROR`. |
| `message` | `string` | Error description. On Android this is the HTTP error response body when there is one, otherwise the Fetch error. |
| `native` | `any` | Android only. The `com.tonyodev.fetch2.Error`. |

### StatusCode

| Member | Value |
| --- | --- |
| `PENDING` | `'pending'` |
| `PAUSED` | `'paused'` |
| `DOWNLOADING` | `'downloading'` |
| `COMPLETED` | `'completed'` |
| `ERROR` | `'error'` |

## Platform notes

- **Saved path**: The `path` in `DownloadEventData` and the value of `getPath()` are `file://` URLs on both platforms. Use `decodeURI(result.path.replace('file://', ''))` if you need a plain file system path, for example to open it with `File.fromPath`.
- **Existing files (iOS)**: An existing file at the destination is replaced, and missing folders in `path` are created.
- **`setTimeout`**: Applies to downloads created after the call. On iOS the background session is created with the first download, so call it before creating any downloads.
- **Background (iOS)**: Downloads use a background `URLSession` configuration, so transfers can continue while the app is suspended. The plugin does not hook `application:handleEventsForBackgroundURLSession:`, so results are only delivered to JavaScript while the app process is alive.
