---
title: Socket.IO
description: A Socket.IO client for NativeScript backed by the official native Socket.IO clients.
---

# Socket.IO

<PluginHeader />

A [Socket.IO](https://socket.io) client that wraps [Socket.IO-Client-Swift](https://github.com/socketio/socket.io-client-swift) `~> 16.1` on iOS and [socket.io-client-java](https://github.com/socketio/socket.io-client-java) `2.1.2` on Android. Both speak the Socket.IO v3/v4 protocol, so use a Socket.IO 3 or 4 server.

## Installation

```bash
npm install @triniwiz/nativescript-socketio
```

The iOS pod requires a deployment target of iOS 12.0 or higher.

For a local development server over plain `http://`, allow cleartext traffic: `NSAppTransportSecurity` (`NSAllowsArbitraryLoads` or an exception domain) on iOS and `android:usesCleartextTraffic="true"` on Android. From the Android emulator, reach your machine at `10.0.2.2`.

## Usage

```ts
import { SocketIO } from '@triniwiz/nativescript-socketio';

const socket = new SocketIO('https://example.com', {
  query: { platform: 'nativescript' },
  auth: { token: 'YOUR_TOKEN' },
});

socket.on('connect', () => {
  console.log('connected');
});

socket.on('chat message', (message) => {
  console.log('received', message);
});

socket.on('disconnect', () => {
  console.log('disconnected');
});

socket.connect();

socket.emit('chat message', { text: 'Hello' });

socket.emit('add user', { username: 'osei' }, (response) => {
  console.log('server acknowledged', response);
});
```

`on()` and `once()` return a function that removes that listener:

```ts
const stop = socket.on('typing', (data) => console.log(data));
stop();
```

The `connect` helper creates a socket and connects it in one call:

```ts
import { connect } from '@triniwiz/nativescript-socketio';

const socket = connect('https://example.com', { query: 'room=lobby' });
```

### Namespaces

```ts
const chat = socket.joinNamespace('/chat');
if (!chat.connected) {
  chat.connect();
}

chat.on('message', (data) => console.log(data));

chat.leaveNamespace();
```

### Acknowledging server events

Handlers receive every argument the server emitted. When the server also asked for an acknowledgement, an `ack` function is appended as the last argument. Call it with the values to send back:

```ts
socket.on('ping-me', (data, ack) => {
  ack('pong', { at: Date.now() });
});
```

### Angular

The package ships an Angular module that provides a single, app-wide `SocketIO` instance.

::: code-group

```ts [NgModule]
import { NgModule } from '@angular/core';
import { SocketIOModule } from '@triniwiz/nativescript-socketio/angular';

@NgModule({
  imports: [
    SocketIOModule.forRoot('https://example.com', {
      query: { platform: 'nativescript' },
    }),
  ],
})
export class AppModule {}
```

```ts [Standalone]
import { importProvidersFrom } from '@angular/core';
import { bootstrapApplication, provideNativeScriptRouter } from '@nativescript/angular';
import { SocketIOModule } from '@triniwiz/nativescript-socketio/angular';
import { AppComponent } from './app/app.component';
import { routes } from './app/app.routes';

bootstrapApplication(AppComponent, {
  providers: [
    provideNativeScriptRouter(routes),
    importProvidersFrom(SocketIOModule.forRoot('https://example.com')),
  ],
});
```

:::

Inject `SocketIO` wherever you need it. Socket callbacks run outside Angular's zone, so wrap state changes in `NgZone.run`:

```ts
import { Component, NgZone, OnDestroy, OnInit } from '@angular/core';
import { SocketIO } from '@triniwiz/nativescript-socketio';

@Component({
  selector: 'app-chat',
  template: `<Label [text]="lastMessage"></Label>`,
})
export class ChatComponent implements OnInit, OnDestroy {
  lastMessage = '';
  private stop: () => void;

  constructor(private socket: SocketIO, private zone: NgZone) {}

  ngOnInit() {
    this.stop = this.socket.on('chat message', (message) => {
      this.zone.run(() => (this.lastMessage = message.text));
    });
    this.socket.connect();
  }

  ngOnDestroy() {
    this.stop();
    this.socket.disconnect();
  }
}
```

The Angular entry point also exports the `SOCKETIO_URL` and `SOCKETIO_OPTIONS` injection tokens, the `socketIOFactory(url, options)` factory, and the `IOOptions` / `SocketIOOptions` types (the same fields as [`SocketOptions`](#options)).

## API

### SocketIO

```ts
new SocketIO(url: string, options?: SocketOptions)
```

Creating a `SocketIO` does not connect it. Call `connect()`.

| Member | Returns | Description |
| --- | --- | --- |
| `connect()` | `void` | Connects, if not already connected. On iOS, sends the `auth` option as the connect payload. |
| `disconnect()` | `void` | Disconnects. |
| `connected` | `boolean` | Whether the socket is connected. |
| `disconnected` | `boolean` | `!connected`. |
| `instance` | native socket | The native `NSCSocketIO` wrapper (iOS) or `io.socket.client.Socket` (Android). |
| `on(event: string, callback: (...payload: any[]) => void)` | `() => void` | Adds a listener. Returns a function that removes it. |
| `once(event: string, callback: (...payload: any[]) => void)` | `() => void` | Adds a listener that fires once. Returns a function that removes it. |
| `off(event: string)` | `void` | Removes all listeners for `event`. |
| `emit(event: string, ...payload: any[])` | `void` | Emits an event with any number of arguments. If the last argument is a function, it is used as the acknowledgement callback and receives the server's response arguments. |
| `joinNamespace(nsp: string)` | `SocketIO` | Returns a socket for the namespace, sharing this socket's connection manager. |
| `leaveNamespace()` | `void` | Leaves the namespace (iOS) or disconnects the namespace socket (Android). |

Payloads are converted between JavaScript and native types: objects, arrays, strings, numbers, booleans and `null` are supported, and `Date` values are sent as ISO strings.

### Options

The second constructor argument is a `SocketOptions` object. Where the JavaScript client and the native iOS client use different names, both are accepted.

| Option | Type | Description |
| --- | --- | --- |
| `query` | `object \| string` | Query parameters sent with the handshake. Merged with any query string already in `url`. |
| `auth` | `object` | Auth payload sent with the connect packet. |
| `extraHeaders` | `{ [key: string]: string }` | Extra headers sent with the handshake. |
| `cookie` | `string \| string[]` | Cookies, for example `'username=osei; Path=/'`. |
| `transports` | `('websocket' \| 'polling')[]` | Restrict to one transport: `['websocket']` or `['polling']`. |
| `forceWebsockets` / `forcePolling` | `boolean` | Same as `transports: ['websocket']` / `['polling']`. |
| `path` | `string` | Server path. Defaults to `/socket.io/`. |
| `secure` | `boolean` | Use TLS. |
| `forceNew` | `boolean` | Create a new connection manager instead of reusing one. |
| `reconnection` (`reconnects`) | `boolean` | Reconnect automatically. Default `true`. |
| `reconnectionAttempts` (`reconnectAttempts`) | `number` | Maximum reconnect attempts. |
| `reconnectionDelay` (`reconnectWait`) | `number` | Delay before reconnecting, in milliseconds. iOS rounds up to whole seconds. |
| `reconnectionDelayMax` (`reconnectWaitMax`) | `number` | Maximum reconnect delay, in milliseconds. iOS rounds up to whole seconds. |
| `randomizationFactor` | `number` | Jitter applied to the reconnect delay. |
| `debug` | `boolean` | Enables verbose native logging. |
| `timeout` | `number` | Connection timeout in milliseconds. Android only. |
| `upgrade`, `rememberUpgrade` | `boolean` | Transport upgrade behavior. Android only. |
| `compress`, `log` | `boolean` | Compress messages / enable logging. iOS only. |

On Android, any other key is forwarded to the matching `IO.Options` builder setter (for example `hostname` to `setHostname`).

### Events

Built-in event names are mapped to each platform's native events:

| Event | iOS | Android |
| --- | --- | --- |
| `connect` | Yes (also `connection`) | Yes (also `connecting`) |
| `disconnect` | Yes | Yes |
| `error` | Yes | Yes, mapped to `connect_error` |
| `reconnect` | Yes | Yes |
| `reconnectAttempt` | Yes | Yes |
| `ping`, `pong` | Yes | No |
| `statusChange` | Yes | No |
| `websocketUpgrade` | Yes | No |

Any other name is treated as a custom server event.

### Functions

| Function | Returns | Description |
| --- | --- | --- |
| `connect(uri: string, options?: SocketOptions)` | `SocketIO` | Creates a socket with `options` and connects it. |
| `serialize(data: any)` | native value | Converts a JavaScript value to the native type used by the client. |
| `deserialize(data: any)` | `any` | Converts a native value back to JavaScript. |

### Angular

| Export | Description |
| --- | --- |
| `SocketIOModule.forRoot(url: string, options?: SocketIOOptions)` | Provides `SocketIO`, `SOCKETIO_URL` and `SOCKETIO_OPTIONS`. |
| `SOCKETIO_URL` | `InjectionToken<string>` with the server URL. |
| `SOCKETIO_OPTIONS` | `InjectionToken<SocketIOOptions>` with the options. |
| `socketIOFactory(url, options)` | Creates the provided `SocketIO` instance. |
| `IOOptions`, `SocketIOOptions` | Option types. `SocketIOOptions` is `Partial<IOOptions>`. |

## Platform notes

- **Namespaces**: On Android, `joinNamespace()` connects the namespace socket immediately if the parent socket is connected. On iOS you always call `connect()` on the returned socket yourself; the `if (!chat.connected)` check above covers both.
- **Acknowledgement timeouts**: On iOS, `emit` with an ack callback never times out.
