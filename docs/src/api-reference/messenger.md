---
title: Messenger
description: Open the system SMS/MMS composer with recipients, body, subject and attachments.
---

# Messenger

<PluginHeader />

Opens the platform's message composer pre-filled with recipients, a body and optional attachments. On iOS it presents `MFMessageComposeViewController` (MessageUI); on Android it launches the default SMS app with an `smsto:`/`mmsto:` intent. The user always confirms the send; the plugin can't send messages silently.

## Installation

```bash
npm install @triniwiz/nativescript-messenger
```

No iOS setup is needed.

On Android the plugin's manifest adds a `FileProvider` with its own authority (`${applicationId}.nsc.messenger.provider`), used to share attachments with the SMS app, and `<queries>` entries so the SMS app is visible on Android 11 and later. No permissions are added.

::: info
The dedicated `FileProvider`, the removal of `SEND_SMS` and the iOS fixes described on this page apply since the release after 1.0.0. With 1.0.0, remove the unused `SEND_SMS` permission from your app's manifest with `tools:node="remove"`.
:::

## Usage

```ts
import { available, send } from '@triniwiz/nativescript-messenger';

if (await available()) {
  try {
    const result = await send(['868-555-1234', '868-555-4321'], 'See you at 7', 'Dinner', [
      {
        fileName: 'menu.jpg',
        mimeType: 'image/jpeg',
        path: '~/assets/menu.jpg',
      },
    ]);
    console.log(result.response, result.message);
  } catch (e) {
    console.error('Could not send', e);
  }
}
```

Every argument to `send` is optional. Call it with no arguments to open an empty composer.

## API

### available()

```ts
available(): Promise<boolean>
```

Resolves `true` if the device can compose messages.

- iOS: `MFMessageComposeViewController.canSendText()`; always `false` on the Simulator.
- Android: `true` if at least one installed app handles `sms:` intents.

### send()

```ts
send(numbers?: string[], message?: string, subject?: string, media?: Attachment[]): Promise<{ response: string; message: string }>
```

| Parameter | Type | Description |
| --- | --- | --- |
| `numbers` | `string[]` | Recipient phone numbers. |
| `message` | `string` | Message body. |
| `subject` | `string` | Message subject. On iOS it is only applied when the device has the subject field turned on. |
| `media` | `Attachment[]` | Attachments. Passing any switches the message to MMS. |

Resolves with:

| `response` | `message` | When |
| --- | --- | --- |
| `'sent'` | `'Message sent.'` | iOS: the user sent the message. Android: the SMS app was opened. |
| `'cancelled'` | `'User cancelled the message.'` | iOS only: the user dismissed the composer. |

Rejects when the device can't send text, when attachments aren't supported, when an attachment can't be read, or, on iOS, when the composer reports a failure.

### Attachment

| Property | Type | Description |
| --- | --- | --- |
| `fileName` | `string` | Optional. Name the attachment is sent under, e.g. `'photo.jpg'`. Defaults to the last segment of `path`. |
| `path` | `string` | Where the file is. See the formats below. |
| `mimeType` | `string` | Optional. Used on iOS to pick the attachment type; ignored on Android. |

`path` accepts:

| Format | Example |
| --- | --- |
| App-relative | `~/assets/photo.jpg` |
| Absolute path | `/data/user/0/com.example/files/photo.jpg` |
| `file://` URL | `file:///var/mobile/.../photo.jpg` |
| Base64 data | `base64://iVBORw0KGgo...` |

On iOS, `image/jpeg` (or `image/jpg`), `image/png`, `image/gif` and `video/mp4` map to their UTIs; any other `mimeType` is sent as `public.data`.

## Platform notes

- **iOS**: the composer is presented modally over the topmost view controller, and the promise settles when the user sends or dismisses it.
- **Android**: `send()` resolves with `'sent'` as soon as the SMS app opens. Android gives no result for this intent, so you can't tell whether the user actually sent or discarded the message. Multiple recipients are joined with `;` (or `,` on Samsung devices). Attachments are copied to an `msgcomposer` folder in the app's external cache before they are shared, so any file the app can read works. The folder is cleared the next time the plugin loads.
