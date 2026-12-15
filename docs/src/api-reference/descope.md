---
title: Descope
description: Descope authentication for NativeScript, with hosted flows, persisted sessions and the Descope core API.
---

# Descope

<PluginHeader />

A NativeScript SDK for [Descope](https://www.descope.com). It wraps [`@descope/core-js-sdk`](https://github.com/descope/descope-js) 2.20.4 for the authentication API (OTP, magic link, passwords, TOTP and more). It adds two native pieces: hosted Descope Flows, which run in `ASWebAuthenticationSession` on iOS and in Chrome Custom Tabs on Android, and a session manager that stores the session in the iOS Keychain or in Android `EncryptedSharedPreferences`.

## Installation

The package is in alpha. `latest` points to `1.0.0-alpha.0`, and the current build is published under the `alpha` tag:

```bash
npm install @triniwiz/nativescript-descope@alpha
```

You need a Descope Project ID, which is on the [project page](https://app.descope.com/settings/project) of the Descope console.

::: info
Session storage, `flow.resume()` and flow launching on Android, the `refreshSessionIfAboutToExpire()` expiry check, and `deepLinkUrl` support on iOS are fixed since the next release (after 1.0.0-alpha.1).
:::

### Android

The plugin brings in `androidx.browser` 1.5.0 (Custom Tabs) and `androidx.security:security-crypto` 1.0.0, and adds a `<queries>` entry for the Custom Tabs service. To get the result of a flow back into the app, set up [Android App Links](https://developer.android.com/training/app-links) for a domain you control, and add a matching intent filter to the NativeScript activity in `App_Resources/Android/src/main/AndroidManifest.xml`:

```xml
<activity android:name="com.tns.NativeScriptActivity" android:launchMode="singleTask">
  <intent-filter android:autoVerify="true">
    <action android:name="android.intent.action.VIEW" />
    <category android:name="android.intent.category.DEFAULT" />
    <category android:name="android.intent.category.BROWSABLE" />
    <data android:scheme="https" android:host="auth.example.com" android:path="/auth" />
    <data android:scheme="https" android:host="auth.example.com" android:path="/magiclink" />
  </intent-filter>
</activity>
```

Some browsers, such as Opera, don't open App Links. For those you can add a second intent filter with a custom scheme and pass that scheme to `flow.start` as `backupCustomScheme`.

### iOS

Flows need no setup. The plugin runs them in an ephemeral `ASWebAuthenticationSession`, which catches the redirect at the end of the flow itself:

- If `deepLinkUrl` uses a custom scheme (for example `myapp://auth`), that URL is the flow's callback.
- If `deepLinkUrl` is an `http(s)` App Link, or you omit it, the plugin uses its built-in `descopeauth://flow` callback. You can pass the same App Link you use on Android.

Magic links that redirect back into the app need [Associated Domains](https://developer.apple.com/documentation/xcode/supporting-associated-domains).

## Usage

### Setup and restoring a session

```ts
import { Descope } from '@triniwiz/nativescript-descope';

Descope.setup({ projectId: 'YOUR_PROJECT_ID' });

export async function restoreSession() {
  try {
    const session = await Descope.sessionManager.loadSession();
    console.log('signed in as', session.user.loginIds);
  } catch (e) {
    console.log('no stored session');
  }
}
```

Call `setup` before you touch any other member. `loadSession()` rejects when nothing is stored.

### OTP sign in

The authentication methods come straight from `@descope/core-js-sdk`. A successful response carries a `JWTResponse`. Pass it to `manageSession` to make it the active session and store it.

```ts
import { Descope } from '@triniwiz/nativescript-descope';

export async function sendCode(email: string) {
  const resp = await Descope.otp.signUpOrIn.email(email);
  if (!resp.ok) {
    throw new Error(resp.error?.errorDescription);
  }
}

export async function verifyCode(email: string, code: string) {
  const resp = await Descope.otp.verify.email(email, code);
  if (!resp.ok) {
    throw new Error(resp.error?.errorDescription);
  }
  await Descope.sessionManager.manageSession(resp.data);
}
```

### Running a flow

Build and host a flow in the Descope [flow editor](https://app.descope.com/flows). Descope-hosted flows live at `https://api.descope.com/login/<projectId>?flow=<flowId>`.

```ts
import { Descope } from '@triniwiz/nativescript-descope';

const flowUrl = 'https://api.descope.com/login/YOUR_PROJECT_ID?flow=sign-up-or-in';
const appLinkUrl = 'https://auth.example.com/auth';

export async function signInWithFlow() {
  const resp = await Descope.flow.start(flowUrl, appLinkUrl);
  if (!resp.ok) {
    throw new Error(resp.error?.errorDescription);
  }
  await Descope.sessionManager.manageSession(resp.data);
}
```

On iOS, `start` resolves when the user finishes the flow. On Android, the flow ends by opening your App Link. Pass that URL to `flow.exchange()`, and the promise that `start` returned then resolves:

```ts
import { Application, isAndroid, AndroidActivityNewIntentEventData } from '@nativescript/core';
import { Descope } from '@triniwiz/nativescript-descope';

if (isAndroid) {
  Application.android.on('activityNewIntent', (args: AndroidActivityNewIntentEventData) => {
    const url: string = args.intent?.getDataString();
    if (!url) {
      return;
    }
    if (url.startsWith('https://auth.example.com/auth')) {
      Descope.flow.exchange(url);
    } else if (url.startsWith('https://auth.example.com/magiclink')) {
      Descope.flow.resume(url);
    }
  });
}
```

`exchange()` itself doesn't throw. If the exchange fails, the promise returned by `start()` rejects.

To run a flow for a user who is already signed in (for example, step-up or adding a passkey), pass the flow ID and the current refresh JWT:

```ts
const session = Descope.sessionManager.session;
await Descope.flow.start(flowUrl, appLinkUrl, undefined, {
  flowId: 'step-up',
  refreshJwt: session.refreshJwt,
});
```

### Calling your backend

```ts
import { Descope } from '@triniwiz/nativescript-descope';

export async function fetchProfile() {
  await Descope.sessionManager.refreshSessionIfAboutToExpire();
  const res = await fetch('https://api.example.com/me', {
    headers: { Authorization: `Bearer ${Descope.sessionManager.session.sessionJwt}` },
  });
  return res.json();
}
```

### Signing out

```ts
import { Descope } from '@triniwiz/nativescript-descope';

export async function signOut() {
  const session = Descope.sessionManager.session;
  if (session) {
    await Descope.logout(session.refreshJwt);
  }
  await Descope.sessionManager.clearSession();
}
```

## API

### Descope

All members are static.

| Member | Type | Description |
| --- | --- | --- |
| `setup(config)` | `void` | Create the SDK. `config` is `{ projectId: string; baseUrl?: string; logger?: Logger; fetch?: typeof fetch }`. `baseUrl` points the SDK at a custom domain, and `logger` takes `log`, `warn` and `error` functions. |
| `sessionManager` | `DescopeSessionManager` | The session manager (see below). |
| `flow` | `DescopeFlow` | Runs hosted flows (see below). |
| `otp`, `magicLink`, `enchantedLink`, `password`, `totp`, `notp`, `webauthn`, `oauth`, `saml`, `accessKey` | | The matching namespaces of `@descope/core-js-sdk`. Every call returns `Promise<SdkResponse<T>>`. See the [Descope client SDK docs](https://docs.descope.com/). |
| `refresh(token?: string)` | `Promise<SdkResponse<JWTResponse>>` | Exchange a refresh JWT for new tokens. |
| `selectTenant(tenantId: string, token?: string)` | `Promise<SdkResponse<JWTResponse>>` | Switch the session's current tenant. |
| `logout(token?: string)` | `Promise<SdkResponse<never>>` | Revoke the session for this refresh JWT. |
| `logoutAll(token?: string)` | `Promise<SdkResponse<never>>` | Revoke all of the user's sessions. |
| `me(token?: string)` | `Promise<SdkResponse<UserResponse>>` | Fetch the current user. |
| `history(token?: string)` | `Promise<SdkResponse<UserHistoryResponse>>` | Fetch the user's sign-in history. |
| `isJwtExpired(token: string)` | `boolean` | Check a JWT's `exp` claim. |
| `getTenants(token: string)` | `string[]` | Tenant IDs in the JWT. |
| `getJwtPermissions(token: string, tenant?: string)` | `string[]` | Permissions in the JWT, at project level or for one tenant. |
| `getJwtRoles(token: string, tenant?: string)` | `string[]` | Roles in the JWT, at project level or for one tenant. |
| `httpClient` | `HttpClient` | The core SDK's HTTP client, for calling Descope endpoints directly. |

### DescopeSessionManager

| Member | Type | Description |
| --- | --- | --- |
| `session` | `DescopeSession \| undefined` | The active session. |
| `isSessionLoading` | `boolean` | `true` until `loadSession()` or `manageSession()` finishes. |
| `loadSession()` | `Promise<DescopeSession>` | Load the stored session for this project. Rejects if none is stored. |
| `manageSession(jwtResponse: JWTResponse)` | `Promise<void>` | Make a sign-in response the active session and store it. Throws if the response has no `refreshJwt` or no `user`. |
| `refreshSessionIfAboutToExpire()` | `Promise<DescopeSession \| undefined>` | Refresh the session if the session JWT has expired or expires within 60 seconds, then store it. If the JWT's expiry can't be read, it also refreshes. |
| `updateTokens(sessionJwt: string, refreshJwt: string)` | `Promise<void>` | Replace the active session's tokens, for example after calling `Descope.refresh` yourself. An empty `refreshJwt` keeps the existing one. |
| `updateUser(userResponse: UserResponse)` | `Promise<void>` | Replace the stored user, for example with the result of `Descope.me()`. |
| `clearSession()` | `Promise<void>` | Remove the active session and its stored copy. This doesn't revoke it on the server, so call `Descope.logout()` for that. |

### DescopeSession

| Property | Type | Description |
| --- | --- | --- |
| `sessionJwt` | `string` | Short-lived JWT to send to your backend. |
| `refreshJwt` | `string` | Longer-lived JWT used to get new session JWTs. |
| `user` | `UserResponse` | The signed-in user. |

### DescopeFlow

| Method | Returns | Description |
| --- | --- | --- |
| `start(flowUrl: string, deepLinkUrl?: string, backupCustomScheme?: string, authentication?: FlowAuthentication)` | `Promise<SdkResponse<JWTResponse>>` | Run a hosted flow. `deepLinkUrl` is the URL the flow redirects to at the end: an App Link on Android. On iOS a custom-scheme URL is used as the callback, and any other value falls back to the built-in one. `backupCustomScheme` is Android only. On Android the promise resolves after `exchange()` is called. |
| `exchange(incomingUrl: string)` | `Promise<void>` | **Android only.** Finish the running flow with the App Link URL the flow redirected to. |
| `resume(incomingUrl: string)` | `Promise<void>` | Continue the running flow after a magic-link redirect into the app. |

### FlowAuthentication

| Property | Type | Description |
| --- | --- | --- |
| `flowId` | `string` | ID of the flow being started. |
| `refreshJwt` | `string` | Refresh JWT of the signed-in user. |

The `DescopeSession`, `DescopeSessionManager`, `DescopeFlow` and `FlowAuthentication` types are exported from the package root. `JWTResponse`, `UserResponse` and `SdkResponse` come from `@descope/core-js-sdk`.

## Platform notes

- **iOS**: flows run in an ephemeral `ASWebAuthenticationSession`, which doesn't share cookies with Safari. `backupCustomScheme` is ignored. If the user cancels, `start()` rejects.
- **iOS**: sessions are stored in the Keychain (service `io.github.triniwiz.plugins.descope.NativeScript`, accessible after first unlock), keyed by project ID.
- **Android**: flows open in a Custom Tab, or in the default browser if no Custom Tabs provider is installed. The App Link host and path must match the `deepLinkUrl` you pass to `start()`. Sessions are stored in `EncryptedSharedPreferences`.
