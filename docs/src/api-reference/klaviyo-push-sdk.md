---
title: Klaviyo Push
description: Klaviyo push notifications for NativeScript, using APNs on iOS and Firebase Cloud Messaging on Android.
---

# Klaviyo Push

<PluginHeader />

Sets up push notifications for Klaviyo: it asks for permission, registers the device, and delivers tokens and messages to your app. On Android it is built on Klaviyo's `push-fcm` 3.3.0 module (`KlaviyoPushService`) and Firebase Cloud Messaging. On iOS it uses APNs with the Klaviyo Swift SDK 4.2.0, and hooks into the app delegate through `GoogleUtilities/AppDelegateSwizzler` 8.0.x. Use it together with [Klaviyo](/api-reference/klaviyo-sdk), which initializes the SDK and receives the token.

## Installation

```bash
npm install @triniwiz/nativescript-klaviyo-sdk @triniwiz/nativescript-klaviyo-push-sdk
```

### iOS

- The plugin merges `aps-environment = development` into your app's entitlements. Turn on the Push Notifications capability for your App ID. Xcode switches the value to `production` when you export a build for App Store or Ad Hoc distribution.
- It also merges `UIBackgroundModes` (`fetch`, `processing`, `remote-notification`) into `Info.plist`.
- The Klaviyo Swift SDK comes in through Swift Package Manager (NativeScript CLI 8.5+). `GoogleUtilities` comes in through CocoaPods.
- Rich push (images) and badge counts need a Notification Service Extension and an App Group. See the [Swift SDK instructions](https://github.com/klaviyo/klaviyo-swift-sdk#rich-push).

### Android

- Add your Firebase `google-services.json` to `App_Resources/Android/`. The plugin applies the `com.google.gms.google-services` Gradle plugin (classpath 4.3.10).
- The plugin merges the `INTERNET`, `WAKE_LOCK`, `ACCESS_NETWORK_STATE` and `POST_NOTIFICATIONS` permissions into your manifest. It also registers an FCM service (`io.github.triniwiz.plugins.klaviyo.push.KlaviyoPush$Service`) that extends Klaviyo's `KlaviyoPushService`.
- By default the Firebase BoM is 33.13.0. To use another version, define a `firebaseBomVersion` Gradle property, for example `ext.firebaseBomVersion = "33.13.0"` in `App_Resources/Android/before-plugins.gradle`.

## Usage

Create the instance and attach the callbacks early, in `app.ts`. iOS delivers the APNs token as soon as registration completes, and on later launches the plugin re-registers on its own if the device was registered before.

```ts
import { Application } from '@nativescript/core';
import { Klaviyo } from '@triniwiz/nativescript-klaviyo-sdk';
import { KlaviyoPush } from '@triniwiz/nativescript-klaviyo-push-sdk';

Klaviyo.initialize('YOUR_PUBLIC_API_KEY');

const push = KlaviyoPush.getInstance();
push.onToken = (token) => Klaviyo.setPushToken(token);
push.onKlaviyoCustomDataMessage = (data) => {
  console.log('Klaviyo custom data', data);
};

Application.run({ moduleName: 'app-root' });
```

When it makes sense in your UI, ask for permission and register:

```ts
import { Klaviyo } from '@triniwiz/nativescript-klaviyo-sdk';
import { KlaviyoPush, AuthorizationStatus } from '@triniwiz/nativescript-klaviyo-push-sdk';

export async function enablePush() {
  const push = KlaviyoPush.getInstance();
  try {
    const status = await push.requestPermission({ ios: { alert: true, badge: true, sound: true } });
    if (status !== AuthorizationStatus.AUTHORIZED && status !== AuthorizationStatus.PROVISIONAL) {
      return;
    }
    await push.registerDeviceForRemoteMessages();
    Klaviyo.setPushToken(await push.getCurrentToken());
  } catch (e) {
    console.log('Push not enabled', e);
  }
}
```

`requestPermission` resolves with `AuthorizationStatus.DENIED` when the user declines. The `catch` above handles registration errors.

::: info
Before the next release (0.0.6 and earlier), `requestPermission` on Android 13+ rejected with `1` instead of resolving with `DENIED`.
:::

### Opens and deep links

- **iOS**: at launch the plugin sets itself as the `UNUserNotificationCenter` delegate. It passes each notification response to Klaviyo, which tracks the open and follows the deep link, and then forwards the response to the delegate that was there before.
- **Android**: Klaviyo tracks opens when it receives the launch intent. Forward intents with `Klaviyo.handleIntent()` as shown in [Opened-push tracking on Android](/api-reference/klaviyo-sdk#opened-push-tracking-on-android).

Klaviyo opens deep links through the system, so they arrive through your app's normal URL handling: `application:openURL:options:` on iOS, and an intent filter on Android. See Klaviyo's deep-linking guides for [iOS](https://github.com/klaviyo/klaviyo-swift-sdk#deep-linking) and [Android](https://github.com/klaviyo/klaviyo-android-sdk#deep-linking).

## API

### KlaviyoPush

#### Static methods

| Method | Returns | Description |
| --- | --- | --- |
| `getInstance()` | `KlaviyoPush` | The shared instance. The first call wires up the native callbacks. |

#### Properties

| Property | Type | Description |
| --- | --- | --- |
| `onToken` | `(token: string) => void` | A new device token. iOS: the APNs token, base64-encoded. Android: the FCM token, fired when Firebase issues a new one. Pass it to `Klaviyo.setPushToken`. |
| `onMessage` | `(message: any, nativeMessage: any) => void` | **Android only.** A Klaviyo notification message was received. `message` is the deserialized `RemoteMessage`. |
| `onNonKlaviyoMessageListener` | `(message: any) => void` | **Android only.** An FCM message that didn't come from Klaviyo. |
| `onKlaviyoCustomDataMessage` | `(data: Record<any, any>, message: any) => void` | Custom key-value pairs from a Klaviyo push. On iOS this fires from `application:didReceiveRemoteNotification:fetchCompletionHandler:` when the payload has `key_value_pairs`, and `message` is `null`. |
| `showNotificationsWhenInForeground` | `boolean` | **iOS only.** Show banners while the app is in the foreground. A payload can also ask for this per notification with `showWhenInForeground`. No effect on Android. |
| `isDeviceRegisteredForRemoteMessages` | `boolean` (read-only) | iOS: `UIApplication.registeredForRemoteNotifications`. Android: whether notifications are enabled for the app. |

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `requestPermission(permissions?: Permissions)` | `Promise<AuthorizationStatus>` | Ask for notification permission and resolve with the result. iOS: `alert`, `badge`, `sound`, `carPlay` and `announcement` are on unless you set them to `false`. `criticalAlert` and `provisional` are opt-in. Android 13+: shows the `POST_NOTIFICATIONS` prompt and resolves with `AUTHORIZED` or `DENIED`. Earlier Android versions resolve with the current status. |
| `hasPermission()` | `Promise<AuthorizationStatus>` | Current permission status. Android only reports `AUTHORIZED` or `DENIED`. |
| `registerDeviceForRemoteMessages()` | `Promise<void>` | iOS: register with APNs. Resolves when registration succeeds and rejects on failure. On the simulator it resolves right away. Android: no-op, because FCM registers automatically. |
| `unregisterDeviceForRemoteMessages()` | `Promise<void>` | iOS: unregister from APNs. Android: no-op. |
| `getCurrentToken()` | `Promise<string>` | iOS: the base64 APNs token. Rejects if the device isn't registered or permission is denied, and waits if the token hasn't arrived yet. Android: the current FCM token. |

### Permissions

```ts
interface Permissions {
  ios?: IOSPermissions;
  android?: AndroidPermissions; // empty, reserved
}

interface IOSPermissions {
  alert?: boolean;
  announcement?: boolean;
  badge?: boolean;
  carPlay?: boolean;
  criticalAlert?: boolean;
  provisional?: boolean;
  sound?: boolean;
}
```

`announcement` applies on iOS 13 to 15 and is on unless you set it to `false`.

### AuthorizationStatus

| Member | Value |
| --- | --- |
| `AUTHORIZED` | `0` |
| `DENIED` | `1` |
| `NOT_DETERMINED` | `2` |
| `PROVISIONAL` | `3` |
| `EPHEMERAL` | `4` |

## Platform notes

- **iOS**: `onMessage` and `onNonKlaviyoMessageListener` never fire. Use `onKlaviyoCustomDataMessage` for data payloads.
- **iOS**: the plugin swizzles the app delegate (`didRegisterForRemoteNotificationsWithDeviceToken`, `didReceiveRemoteNotification:fetchCompletionHandler:`, `openURL:options:`) and replaces the `UNUserNotificationCenter` delegate when the app finishes launching. An existing notification-center delegate is kept and called for notifications Klaviyo doesn't handle.
- **Android**: `showNotificationsWhenInForeground`, `registerDeviceForRemoteMessages()` and `unregisterDeviceForRemoteMessages()` do nothing. Klaviyo's `KlaviyoPushService` displays Klaviyo notifications and forwards refreshed tokens to Klaviyo itself.
- **Android**: the plugin's FCM service takes over `com.google.firebase.MESSAGING_EVENT`. If you also use another FCM plugin, only one service receives messages. Non-Klaviyo messages are delivered to `onNonKlaviyoMessageListener`.
