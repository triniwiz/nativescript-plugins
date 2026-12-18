---
title: Server-Sent Events
description: A native Server-Sent Events (EventSource) client for iOS and Android.
---

# Server-Sent Events

<PluginHeader />

A client for [Server-Sent Events](https://html.spec.whatwg.org/multipage/server-sent-events.html) streams. On iOS it wraps [IKEventSource](https://github.com/triniwiz/EventSource) (the `v7` branch of a fork); on Android it bundles the `com.tylerjroach.eventsource` client, built on Netty 4.1.

## Installation

```bash
npm install @triniwiz/nativescript-sse
```

Android requires `minSdkVersion` 21 or higher; the plugin's `include.gradle` sets it. The plugin also adds a `pickFirst 'META-INF/io.netty.versions.properties'` packaging rule for Netty, so no extra Gradle setup is needed.

If your stream URL uses plain `http://`, allow cleartext traffic: `NSAppTransportSecurity` on iOS and `android:usesCleartextTraffic="true"` on Android.

## Usage

The connection opens as soon as you create an `SSE` instance.

```ts
import { SSE } from '@triniwiz/nativescript-sse';

const sse = new SSE('https://example.com/stream', {
  Authorization: 'Bearer YOUR_TOKEN',
});

sse.addEventListener('open', () => {
  console.log('connected');
});

sse.addEventListener('message', (event) => {
  console.log(event.message.lastEventId, event.message.data);
});

sse.addEventListener('price', (event) => {
  const price = JSON.parse(event.message.data);
  console.log('price update', price);
});

sse.addEventListener('error', (event) => {
  console.error(event.error);
});

sse.close();
```

`'message'` receives events that have no `event:` field (or `event: message`). Any other name receives the events whose `event:` field matches.

### Observable events

Each instance also exposes an `events` `Observable` that broadcasts every message. This is the API older versions documented.

```ts
sse.events.on('onConnect', (args) => {
  console.log('connected', args.object.connected);
});

sse.events.on('onMessage', (args) => {
  console.log(args.object.event, args.object.message.data);
});

sse.events.on('onError', (args) => {
  console.error(args.object.error);
});
```

## API

### SSE

```ts
new SSE(url: string, headers?: Record<string, string>)
```

| Parameter | Type | Description |
| --- | --- | --- |
| `url` | `string` | The stream URL. |
| `headers` | `Record<string, string>` | Extra request headers. Defaults to `{}`. |

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `addEventListener(event: string, handler: (data) => void)` | `void` | Registers `handler` for a listener event (see below) or a named SSE event. |
| `removeEventListener(event: string, handler: (data) => void)` | `void` | Removes a handler added with `addEventListener`. |
| `connect()` | `void` | Opens the connection. The constructor already calls this; use it to reconnect after `close()`. |
| `close()` | `void` | Closes the connection and stops automatic reconnects. |

#### Properties

| Property | Type | Description |
| --- | --- | --- |
| `events` | `Observable` | Broadcasts the `on*` events below. |

### Listener events

Events passed to `addEventListener`. Handlers receive a plain object.

| Event | Handler data | Description |
| --- | --- | --- |
| `open` | `{ connected: true }` | The connection opened. |
| `message` | `{ event: string, message: { data: string, lastEventId: string } }` | An unnamed message arrived. |
| `<name>` | same as `message` | A message with `event: <name>` arrived. |
| `error` | `{ error: string }` | The connection failed. `error` is the native error message. |
| `close` | `{ willReconnect: boolean }` | The connection closed. `willReconnect` is `false` after `close()`. |

On Android, `message.origin` is also set. The handler data types are exported as `OpenEventData`, `MessageEventData`, `ErrorEventData` and `CloseEventData`.

### Observable events

Events emitted on `sse.events`. The event data is in `args.object`.

| Event | `args.object` | Platforms |
| --- | --- | --- |
| `onConnect` | `{ connected: true }` | iOS, Android |
| `onMessage` | `{ event, message: { data, lastEventId } }` | iOS, Android |
| `onError` | `{ error: string }` | iOS, Android |
| `onComment` | `{ comment: string }` | Android only |
| `willReconnect` | `{ willReconnect: boolean }` | iOS, Android |

## Platform notes

- **iOS**: After the stream ends or fails, the plugin reconnects after 2 seconds and sends the last event ID it received. It does this whether or not the server asked for a reconnect, to match the Android behavior. Calling `close()` stops reconnecting until you call `connect()` again.
- **iOS**: `onMessage` on `events` fires for unnamed messages and for named events that have at least one `addEventListener` handler. On Android it fires for every message.
- **Android**: Comment lines (`: ...`) are surfaced through the `onComment` observable event. iOS does not report comments.
