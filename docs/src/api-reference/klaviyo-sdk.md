---
title: Klaviyo
description: Identify Klaviyo profiles, track events and show in-app forms from NativeScript.
---

# Klaviyo

<PluginHeader />

Bindings for the Klaviyo mobile SDKs: [klaviyo-swift-sdk](https://github.com/klaviyo/klaviyo-swift-sdk) 4.2.0 (`KlaviyoSwift` and `KlaviyoForms`) on iOS and [klaviyo-android-sdk](https://github.com/klaviyo/klaviyo-android-sdk) 3.3.0 (`analytics` and `forms`) on Android. Use it to identify profiles, track events, show in-app forms and register push tokens. To receive push notifications, add [Klaviyo Push](/api-reference/klaviyo-push-sdk) as well.

## Installation

```bash
npm install @triniwiz/nativescript-klaviyo-sdk
```

- **iOS**: the Klaviyo Swift SDK comes in through Swift Package Manager, declared in the plugin's `nativescript.config.ts`. You need NativeScript CLI 8.5 or newer (see [Troubleshooting](/guide/troubleshooting)).
- **Android**: the Klaviyo artifacts come from JitPack. The plugin's `include.gradle` adds that repository for you.

No permissions or plist keys are required for analytics or in-app forms.

::: info
Root exports of `ProfileAttributeKey` and `EventName`, and identical `setProfile` / `createEvent` behavior on iOS and Android, are available since the next release (after 0.0.6).
:::

## Usage

### Initialize

Call `initialize` with your public API key (your Site ID) before any other method, ideally in `app.ts` before `Application.run`. On iOS, any other method called before `initialize` throws `Klaviyo not initialized`. On Android, the native SDK logs an error and drops the call.

```ts
import { Application } from '@nativescript/core';
import { Klaviyo } from '@triniwiz/nativescript-klaviyo-sdk';

Klaviyo.initialize('YOUR_PUBLIC_API_KEY');

Application.run({ moduleName: 'app-root' });
```

### Identify a profile

Set identifiers one at a time:

```ts
import { Klaviyo } from '@triniwiz/nativescript-klaviyo-sdk';

Klaviyo.setEmail('kermit@example.com');
Klaviyo.setPhoneNumber('+15555555555');
Klaviyo.setExternalId('12345');
```

Or replace the whole profile with `setProfile`. Every field is optional:

```ts
import { Klaviyo, Profile } from '@triniwiz/nativescript-klaviyo-sdk';

const profile: Profile = {
  email: 'kermit@example.com',
  phoneNumber: '+15555555555',
  externalId: '12345',
  firstName: 'Kermit',
  lastName: 'The Frog',
  location: { city: 'Boston', country: 'US' },
  properties: { loyaltyTier: 'gold' },
};

Klaviyo.setProfile(profile);
```

### Profile attributes

Set a single attribute with a `ProfileAttributeKey`. For your own attributes, use `ProfileAttributeKey.CUSTOM` and pass the attribute name as the third argument:

```ts
import { Klaviyo, ProfileAttributeKey } from '@triniwiz/nativescript-klaviyo-sdk';

Klaviyo.setProfileAttribute(ProfileAttributeKey.FIRST_NAME, 'Kermit');
Klaviyo.setProfileAttribute(ProfileAttributeKey.CITY, 'Boston');
Klaviyo.setProfileAttribute(ProfileAttributeKey.CUSTOM, 'gold', 'loyaltyTier');
```

### Reset the profile

Call this on logout to clear the identifiers the SDK has stored:

```ts
Klaviyo.resetProfile();
```

### Track events

`name` is one of Klaviyo's built-in metrics (the `EventName` enum, or the strings `'Opened App'`, `'Viewed Product'`, `'Added to Cart'` and `'Started Checkout'`) or any custom string.

```ts
import { Klaviyo, EventName } from '@triniwiz/nativescript-klaviyo-sdk';

Klaviyo.createEvent({
  name: EventName.STARTED_CHECKOUT,
  value: 99,
  properties: { products: ['SKU1', 'SKU2'] },
});

Klaviyo.createEvent({ name: 'Wishlist Shared' });
```

### In-app forms

```ts
Klaviyo.registerForInAppForms();
```

After you register, the SDK loads your account's forms and shows at most one at a time, according to the targeting and behavior you set in Klaviyo. You can call it any time after `initialize`. Calling it more than once per session is safe.

### Push tokens

Pass the device token to Klaviyo so it can target the device. [Klaviyo Push](/api-reference/klaviyo-push-sdk) delivers the token in the format this method expects:

```ts
import { Klaviyo } from '@triniwiz/nativescript-klaviyo-sdk';
import { KlaviyoPush } from '@triniwiz/nativescript-klaviyo-push-sdk';

KlaviyoPush.getInstance().onToken = (token) => Klaviyo.setPushToken(token);
```

### Opened-push tracking on Android

On Android, Klaviyo records a push open when it is given the launch intent. Forward the intents from your activity:

```ts
import { Application, isAndroid, AndroidActivityBundleEventData, AndroidActivityNewIntentEventData } from '@nativescript/core';
import { Klaviyo } from '@triniwiz/nativescript-klaviyo-sdk';

if (isAndroid) {
  Application.android.on('activityCreated', (args: AndroidActivityBundleEventData) => {
    Klaviyo.handleIntent(args.activity.getIntent());
  });
  Application.android.on('activityNewIntent', (args: AndroidActivityNewIntentEventData) => {
    Klaviyo.handleIntent(args);
  });
}
```

On iOS, the Klaviyo Push plugin tracks opens automatically.

## API

### Klaviyo

All members are static.

| Method | Returns | Description |
| --- | --- | --- |
| `initialize(key: string)` | `void` | Initialize the SDK with your public API key (Site ID). Call it first. |
| `setEmail(email: string)` | `void` | Set the profile email. |
| `getEmail()` | `string` | Current profile email. |
| `setPhoneNumber(phoneNumber: string)` | `void` | Set the profile phone number (E.164). |
| `getPhoneNumber()` | `string` | Current profile phone number. |
| `setExternalId(externalId: string)` | `void` | Set your own identifier for the profile. |
| `getExternalId()` | `string` | Current external ID. |
| `setProfile(value: Profile)` | `void` | Replace the current profile. |
| `setProfileAttribute(key: ProfileAttributeKey, value: string, customKey?: string)` | `void` | Set one attribute. For `ProfileAttributeKey.CUSTOM`, `customKey` is the attribute name. |
| `resetProfile()` | `void` | Clear the stored profile identifiers. |
| `createEvent(event)` | `void` | Track an event. `event` is `{ name: string; properties?: Record<string, any>; value?: number }`. |
| `registerForInAppForms()` | `void` | Start showing in-app forms. |
| `setPushToken(token: string)` | `void` | Register the device's push token with Klaviyo. iOS expects the APNs token base64-encoded (or an `NSData`). Android expects the FCM token. |
| `getPushToken()` | `string` | The push token Klaviyo has stored. |
| `handleIntent(value)` | `void` | **Android only.** Hand an `android.content.Intent`, or an event object with an `intent` property, to Klaviyo so it can track push opens. iOS: no-op. |
| `handleNotification(message, deepLink?: (url: string) => void)` | `boolean` | **iOS only.** Hand a `UNNotificationResponse` to Klaviyo. Returns `true` if Klaviyo handled it, and calls `deepLink` with the notification's URL. Only needed if you handle notification responses yourself. On Android it always returns `false`. |

### Profile

All fields are optional.

| Property | Type | Description |
| --- | --- | --- |
| `email` | `string` | |
| `phoneNumber` | `string` | E.164 format. |
| `externalId` | `string` | Your own identifier. |
| `firstName` | `string` | |
| `lastName` | `string` | |
| `organization` | `string` | |
| `title` | `string` | |
| `image` | `string` | Image URL. |
| `location` | `Location` | |
| `properties` | `{ [key: string]: any }` | Extra properties. Keys that match a `ProfileAttributeKey` value (for example `'city'`) set that attribute. Any other key becomes a custom property. |
| `anonymousId` | `string` | Android only. The iOS SDK manages the anonymous ID itself. |

### Location

All fields are optional: `address1`, `address2`, `city`, `region`, `country`, `zip`, `timezone` (strings) and `latitude`, `longitude` (numbers).

### ProfileAttributeKey

Exported from the package root.

| Member | Value | Notes |
| --- | --- | --- |
| `ADDRESS1` | `'address1'` | |
| `ADDRESS2` | `'address2'` | |
| `ANONYMOUS_ID` | `'anonymousId'` | No-op on iOS. |
| `CITY` | `'city'` | |
| `COUNTRY` | `'country'` | |
| `CUSTOM` | `'custom'` | Pass the attribute name as `customKey`. |
| `EMAIL` | `'email'` | Same as `setEmail`. |
| `EXTERNAL_ID` | `'externalId'` | Same as `setExternalId`. |
| `FIRST_NAME` | `'firstName'` | |
| `IMAGE` | `'image'` | |
| `LAST_NAME` | `'lastName'` | |
| `LATITUDE` | `'latitude'` | |
| `LONGITUDE` | `'longitude'` | |
| `ORGANIZATION` | `'organization'` | |
| `PHONE_NUMBER` | `'phoneNumber'` | Same as `setPhoneNumber`. |
| `PUSH_STATE` | `'pushState'` | No-op on iOS. |
| `PUSH_TOKEN` | `'pushToken'` | Same as `setPushToken`. |
| `REGION` | `'region'` | |
| `TIMEZONE` | `'timezone'` | No-op on iOS. |
| `TITLE` | `'title'` | |
| `ZIP` | `'zip'` | |

### EventName

Exported from the package root: `OPENED_APP = 'Opened App'`, `VIEWED_PRODUCT = 'Viewed Product'`, `ADDED_TO_CART = 'Added to Cart'`, `STARTED_CHECKOUT = 'Started Checkout'`. `createEvent` also accepts these strings directly.

## Platform notes

- **iOS**: `ANONYMOUS_ID`, `PUSH_STATE` and `TIMEZONE` aren't supported by the Klaviyo Swift SDK, so `setProfileAttribute` ignores them. Set the time zone through `setProfile({ location: { timezone } })` instead. `anonymousId` in `setProfile` is ignored on iOS.
- Push notification setup (APNs, FCM, permission prompts) lives in [Klaviyo Push](/api-reference/klaviyo-push-sdk). For rich push, badge counts and deep links, see the [Swift](https://github.com/klaviyo/klaviyo-swift-sdk) and [Android](https://github.com/klaviyo/klaviyo-android-sdk) SDK READMEs.
