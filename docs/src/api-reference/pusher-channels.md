---
title: Pusher Channels
description: Subscribe to public, private and presence Pusher Channels from NativeScript using the native Pusher clients.
---

# Pusher Channels

<PluginHeader />

A client for [Pusher Channels](https://pusher.com/channels). It wraps [PusherSwift](https://github.com/pusher/pusher-websocket-swift) `~> 10.1.5` on iOS and [pusher-java-client](https://github.com/pusher/pusher-websocket-java) `2.4.1` on Android, behind one API modeled on `pusher-js`.

## Installation

```bash
npm install @triniwiz/nativescript-pusher-channels
```

The iOS pod requires a deployment target of iOS 14.0 or higher.

Pusher connects over WebSockets, so no extra permissions are needed beyond `android.permission.INTERNET`, which NativeScript apps include by default. If you point `authEndpoint` at a plain `http://` URL during development, allow cleartext traffic (`NSAppTransportSecurity` on iOS, `android:usesCleartextTraffic="true"` on Android).

## Usage

### Connect and subscribe

```ts
import { TNSPusher, ConnectionStatus } from '@triniwiz/nativescript-pusher-channels';

const pusher = new TNSPusher('APP_KEY', {
  cluster: 'eu',
});

pusher.connection.bind('state_change', (states) => {
  console.log(`${states.previous} -> ${states.current}`);
});

pusher.connection.bind('connected', () => {
  console.log(pusher.connection.state === ConnectionStatus.CONNECTED);
});

pusher.connect();

const channel = pusher.subscribe('my-channel');

channel.bind('pusher:subscription_succeeded', () => {
  console.log('subscribed');
});

channel.bind('my-event', (event) => {
  console.log(event.eventName, event.data);
});
```

Event payloads are passed as `{ channelName, eventName, data, userId }`. `data` is parsed as JSON when possible; otherwise it is the raw string.

### Private and presence channels

Channels whose names start with `private-` or `presence-` need authorization. Either point the plugin at your auth endpoint:

```ts
const pusher = new TNSPusher('APP_KEY', {
  cluster: 'eu',
  authEndpoint: 'https://example.com/pusher/auth',
  auth: {
    headers: { Authorization: 'Bearer YOUR_SESSION_TOKEN' },
    params: { userId: '42' },
  },
});
```

The plugin POSTs `socket_id` and `channel_name` as form data to `authEndpoint`, with `auth.params` appended to the URL as a query string and `auth.headers` sent as request headers.

Or use a `TNSAuthorizer` to run the request yourself. Call `completed()` with the JSON body returned by your server (for example `{"auth":"key:signature"}`, plus `channel_data` for presence channels), or with `null` and an error message on failure.

```ts
import { Http } from '@nativescript/core';
import { TNSPusher, TNSAuthorizer } from '@triniwiz/nativescript-pusher-channels';

const authorizer = new TNSAuthorizer((channelName, socketID) => {
  Http.request({
    method: 'POST',
    url: 'https://example.com/pusher/auth',
    headers: { 'Content-Type': 'application/json' },
    content: JSON.stringify({ channel_name: channelName, socket_id: socketID }),
  })
    .then((response) => authorizer.completed(response.content.toString()))
    .catch((error) => authorizer.completed(null, error.message));
});

const pusher = new TNSPusher('APP_KEY', { cluster: 'eu', authorizer });
pusher.connect();

const channel = pusher.subscribe('private-chat');

channel.bind('pusher:subscription_error', (event) => {
  console.error('auth failed', event.data);
});

channel.bind('client-typing', (event) => {
  console.log(event.userId, 'is typing');
});

channel.trigger('typing', { typing: true });
```

A `TNSAuthorizer` can only be attached to one `TNSPusher`. Passing an already attached instance throws `Cannot use previously attached TNSAuthorizer.`

## API

### TNSPusher

```ts
new TNSPusher(apiKey: string, options?: Options)
```

| Member | Returns | Description |
| --- | --- | --- |
| `connect()` | `void` | Opens the connection. |
| `disconnect()` | `void` | Closes the connection. |
| `subscribe(channelName: string)` | `TNSPusherChannel` | Subscribes to a channel. Returns the existing channel if already subscribed. The `private-` and `presence-` prefixes select the channel type. |
| `unsubscribe(channelName: string)` | `void` | Unsubscribes from a channel. |
| `unsubscribeAll()` | `void` | Unsubscribes from every channel. |
| `bind(callback: (event) => void)` | `this` | Receives every event on every subscribed channel. |
| `unbind(callback: Function)` | `void` | Removes a callback added with `bind`. |
| `connection` | `TNSPusherConnection` | The connection object. |
| `ios` | `Pusher` | Native PusherSwift instance (iOS). |
| `android` | `com.pusher.client.Pusher` | Native Pusher instance (Android). |

### Options

| Option | Type | Description | Platforms |
| --- | --- | --- | --- |
| `cluster` | `string` | Pusher cluster, for example `'eu'` or `'us2'`. | iOS, Android |
| `host` | `string` | Custom host. Takes precedence over `cluster`. | iOS, Android |
| `forceTLS` | `boolean` | Use `wss://`. Default `true`. | iOS, Android |
| `activityTimeout` | `number` | Seconds of inactivity before the client pings the server (iOS); milliseconds on Android. | iOS, Android |
| `authEndpoint` | `string` | URL used to authorize private and presence channels. | iOS, Android |
| `auth` | `{ headers?: Object; params?: Object }` | Headers and query parameters sent to `authEndpoint`. | iOS, Android |
| `authorizer` | `TNSAuthorizer` | Custom authorizer. Takes precedence over `authEndpoint`. | iOS, Android |
| `autoReconnect` | `boolean` | Reconnect automatically after a dropped connection. Default `true`. | iOS |
| `port` | `number` | Custom port. | iOS |
| `pongTimeout` | `number` | Milliseconds to wait for a pong before reconnecting. | Android |
| `wsPort` | `number` | Port for unencrypted connections. | Android |
| `wssPort` | `number` | Port for TLS connections. | Android |

Android always reconnects automatically; `autoReconnect` only applies on iOS.

### TNSPusherConnection

| Member | Returns | Description |
| --- | --- | --- |
| `bind(event: string, callback: Function)` | `void` | Listens for a connection event (table below). |
| `unbind(event: string, callback?: Function)` | `void` | Removes a callback added with `bind`. |
| `state` | `ConnectionStatus` | Current connection state. `undefined` until the first state change. |

Connection events:

| Event | Callback argument | Platforms |
| --- | --- | --- |
| `state_change` | `ConnectionStatusEvent` (`{ previous, current }`) | iOS, Android |
| `connected` | none. Fires when the state goes from connecting or reconnecting to connected. | iOS, Android |
| `error` | `{ event: 'error', msg, channelName, data }`. `msg` is the error message; `data` is the raw error payload. | iOS, Android |
| `ping` | `'ping'` | iOS |
| `pong` | `'pong'` | iOS |

On Android, `state_change` and `connected` are delivered through the listener registered by `connect()`, so they only fire after you call `connect()`.

### TNSPusherChannel

| Member | Returns | Description |
| --- | --- | --- |
| `name` | `string` | Channel name. |
| `bind(event: string, callback: (event) => void)` | `void` | Listens for an event on this channel. |
| `unbind(event: string, callback?: Function)` | `void` | Removes a callback added with `bind`, or every callback for `event` when `callback` is omitted. |
| `trigger(event: string, data: Object)` | `void` | Sends a client event. Only works on `private-` and `presence-` channels; the `client-` prefix is added if missing. Ignored on public channels. |

Besides your own events, a channel can bind:

| Event | Callback argument |
| --- | --- |
| `pusher:subscription_succeeded` | none |
| `pusher:subscription_error` | `{ channelName, data }`. On Android `data` is `{ code: null, message }`. |

Channel event callbacks receive:

| Property | Type | Description |
| --- | --- | --- |
| `channelName` | `string` | Channel the event arrived on. |
| `eventName` | `string` | Event name. |
| `data` | `any` | Event payload, JSON-parsed when possible. |
| `userId` | `string` | Sender's user ID for client events on presence channels. |

### TNSAuthorizer

```ts
new TNSAuthorizer(callback: (channelName: string, socketID: string) => void)
```

| Member | Description |
| --- | --- |
| `callback` | The function passed to the constructor. Called when a private or presence channel needs authorization. |
| `completed(value?: string, error?: string)` | Finishes the pending authorization. Pass the JSON auth response as `value`, or `null` and an `error` message. |

### ConnectionStatus

| Member | Value |
| --- | --- |
| `INITIALIZED` | `'initialized'` |
| `CONNECTING` | `'connecting'` |
| `CONNECTED` | `'connected'` |
| `DISCONNECTING` | `'disconnecting'` |
| `DISCONNECTED` | `'disconnected'` |
| `RECONNECTING` | `'reconnecting'` |

### Interfaces

```ts
interface ConnectionStatusEvent {
  current: ConnectionStatus;
  previous: ConnectionStatus;
}

interface ChannelEventMap {
  binding: any;
  callback: Function;
}
```

## Platform notes

- **Presence members**: Member added/removed events and the member list are not exposed on either platform. Presence channels otherwise behave like private channels.
- **Android authorizer**: Authorization runs on Pusher's background thread and blocks until `completed()` is called, for up to 120 seconds.
- **`trigger()` data**: Android serializes objects with `JSON.stringify`; iOS hands the value to PusherSwift as-is.
