---
title: Stripe
description: Stripe payments for NativeScript, with PaymentSheet, a native card field, PaymentIntents and SetupIntents with 3D Secure, Apple Pay and Google Pay.
---

# Stripe

<PluginHeader />

Bindings for the Stripe mobile SDKs: [stripe-ios](https://github.com/stripe/stripe-ios) 22.8.x (the `Stripe` and `Stripe/Stripe3DS2` pods) and [stripe-android](https://github.com/stripe/stripe-android) 20.17.0. The plugin provides:

- **PaymentSheet**: Stripe's prebuilt payment UI, including Apple Pay and Google Pay.
- **CreditCardView**: a native card-entry field.
- **Stripe**: an API client that creates tokens, sources and payment methods, and confirms or authenticates PaymentIntents and SetupIntents, including 3D Secure / SCA.
- **Standard Integration**: the older `STPPaymentContext` / `PaymentSession` flow.

## Installation

```bash
npm install @triniwiz/nativescript-stripe
```

### Initialize

Call `init` with your publishable key in `app.ts`, **before** `Application.run`. On iOS it sets the default publishable key. On Android it initializes `PaymentConfiguration` and creates the `PaymentSheet` when the main activity is created. If `init` runs after that point, `PaymentSheet` won't work on Android.

```ts
import { Application } from '@nativescript/core';
import { init } from '@triniwiz/nativescript-stripe';

init('pk_test_...');

Application.run({ moduleName: 'app-root' });
```

### Android

- The plugin sets `minSdkVersion 21` and brings in `com.stripe:stripe-android:20.17.0`.
- **Google Pay** (through PaymentSheet) also needs the Wallet API flag inside `<application>` in `App_Resources/Android/src/main/AndroidManifest.xml`:

  ```xml
  <meta-data android:name="com.google.android.gms.wallet.api.enabled" android:value="true" />
  ```

### iOS

- The Stripe SDK comes in through CocoaPods (`Stripe ~> 22.8.1`).
- The plugin adds `NSCameraUsageDescription` ("Requires access to camera to scan cards.") for card scanning. To change the wording, set the key in your app's `Info.plist`.
- **Return URL**: 3D Secure and redirect-based payment methods return to your app through a URL. Register a URL scheme in `App_Resources/iOS/Info.plist`, and pass a URL with that scheme as `returnURL` or `returnUrl`:

  ```xml
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLSchemes</key>
      <array>
        <string>myapp</string>
      </array>
    </dict>
  </array>
  ```

  When the plugin loads, it adds `application:openURL:options:` and `application:continueUserActivity:restorationHandler:` handlers to the app delegate, and they forward Stripe URLs to the SDK. If you assign your own `Application.ios.delegate`, do it before the plugin is imported, or call `handleOpenURL` / `handleContinueUserActivity` from your delegate.
- **Apple Pay** (through PaymentSheet or the Standard Integration) needs an Apple Merchant ID and the Apple Pay capability. Add the merchant ID to `App_Resources/iOS/app.entitlements`:

  ```xml
  <key>com.apple.developer.in-app-payments</key>
  <array>
    <string>merchant.com.example.app</string>
  </array>
  ```

## Usage

### PaymentSheet

PaymentSheet is the recommended integration. First, your backend creates a PaymentIntent (or SetupIntent), plus a Customer and an ephemeral key if you want saved cards. The app then shows the sheet with the client secret. See Stripe's [PaymentSheet guide](https://stripe.com/docs/payments/accept-a-payment?platform=ios) for the server side.

```ts
import { PaymentSheet } from '@triniwiz/nativescript-stripe/paymentSheet';

export async function checkout() {
  const res = await fetch('https://api.example.com/payment-sheet', { method: 'POST' });
  const { paymentIntent, customer, ephemeralKey } = await res.json();

  try {
    await PaymentSheet.presentWithPaymentIntent(paymentIntent, {
      merchantDisplayName: 'Example, Inc.',
      allowsDelayedPaymentMethods: false,
      customerConfig: { id: customer, ephemeralKey },
      applePayConfig: { merchantId: 'merchant.com.example.app', merchantCountryCode: 'US' },
      googlePayConfig: { environment: 'test', countryCode: 'US', currencyCode: 'USD' },
      returnURL: 'myapp://stripe-redirect',
      style: 'auto',
      primaryButtonColor: '#635bff',
    });
    console.log('Payment complete');
  } catch (e) {
    if (e.message === 'cancelled') {
      console.log('User closed the sheet');
    } else {
      console.log('Payment failed', e);
    }
  }
}
```

To save a payment method without charging it, call `PaymentSheet.presentWithSetupIntent(setupIntentClientSecret, config)`.

The configuration object is optional. Without it, the sheet uses Stripe's defaults. Both methods resolve on completion, reject with `Error('cancelled')` when the user closes the sheet, and reject with the Stripe error (available as `error.native`) when the payment fails.

::: info
On iOS, calling these methods without a configuration, and the `cancelled` / failure results, work as described here since the next release (after 9.0.1). Earlier versions threw without a config and rejected with `unknown`.
:::

### CreditCardView

`CreditCardView` is a native card field: `STPPaymentCardTextField` on iOS and `CardMultilineWidget` on Android. Read its `cardParams` and pass them to the `Stripe` client.

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:stripe="@triniwiz/nativescript-stripe"
      navigatingTo="navigatingTo">
  <StackLayout padding="16">
    <stripe:CreditCardView id="card" height="150" showPostalCode="false" />
    <Button text="Pay" tap="{{ pay }}" />
    <Label text="{{ status }}" textWrap="true" />
  </StackLayout>
</Page>
```

```ts
import { EventData, Observable, Page } from '@nativescript/core';
import { CreditCardView, Stripe, StripePaymentIntentParams } from '@triniwiz/nativescript-stripe';

const stripe = new Stripe('pk_test_...');

class CheckoutModel extends Observable {
  status = '';

  constructor(private page: Page) {
    super();
  }

  pay() {
    const card = this.page.getViewById<CreditCardView>('card');
    const params = card.cardParams;
    if (!params) {
      this.set('status', 'Card is incomplete');
      return;
    }
    params.name = 'Jane Doe';

    stripe.createPaymentMethod(params, async (error, pm) => {
      if (error) {
        this.set('status', error.message);
        return;
      }
      const res = await fetch('https://api.example.com/payment-intent', { method: 'POST' });
      const { clientSecret } = await res.json();

      const confirm = new StripePaymentIntentParams();
      confirm.clientSecret = clientSecret;
      confirm.paymentMethodId = pm.id;
      confirm.returnURL = 'myapp://stripe-redirect';

      stripe.confirmPaymentIntent(confirm, (err, intent) => {
        this.set('status', err ? err.message : `Status: ${intent.status}`);
      });
    });
  }
}

export function navigatingTo(args: EventData) {
  const page = args.object as Page;
  page.bindingContext = new CheckoutModel(page);
}
```

`confirmPaymentIntent` and `confirmSetupIntent` present the 3D Secure challenge when the card needs one. If your backend confirms the intent and it comes back with `requires_action`, finish it on the device with `authenticatePaymentIntent(clientSecret, returnUrl, cb)` or `authenticateSetupIntent(clientSecret, returnUrl, cb)`.

Listen for input changes with the view's events:

```ts
import { EventData } from '@nativescript/core';
import { CreditCardView, NumberChangedEvent } from '@triniwiz/nativescript-stripe';

export function onCardLoaded(args: EventData) {
  const card = args.object as CreditCardView;
  card.on('numberChanged', (e: NumberChangedEvent) => {
    console.log('number', e.number);
  });
}
```

Attach the handler with `loaded="onCardLoaded"` on the `stripe:CreditCardView` element, or bind an event directly in XML, for example `numberChanged="{{ onNumberChanged }}"`.

#### Frameworks

::: code-group

```ts [Angular module]
import { NgModule, NO_ERRORS_SCHEMA } from '@angular/core';
import { NativeScriptCommonModule } from '@nativescript/angular';
import { CreditCardViewModule } from '@triniwiz/nativescript-stripe/angular';
import { CheckoutComponent } from './checkout.component';

@NgModule({
  imports: [NativeScriptCommonModule, CreditCardViewModule],
  declarations: [CheckoutComponent],
  schemas: [NO_ERRORS_SCHEMA],
})
export class CheckoutModule {}
```

```ts [Angular component]
import { Component, ElementRef, ViewChild } from '@angular/core';
import { CreditCardView, NumberChangedEvent } from '@triniwiz/nativescript-stripe';

@Component({
  selector: 'app-checkout',
  standalone: false,
  template: `<CreditCardView #card height="150" [showPostalCode]="false" (numberChanged)="onNumber($event)"></CreditCardView>`,
})
export class CheckoutComponent {
  @ViewChild('card') card: ElementRef<CreditCardView>;

  onNumber(args: NumberChangedEvent) {
    console.log(args.number);
  }

  get cardParams() {
    return this.card.nativeElement.cardParams;
  }
}
```

```ts [Vue]
import Vue from 'nativescript-vue';
import CreditCardViewPlugin from '@triniwiz/nativescript-stripe/vue';

Vue.use(CreditCardViewPlugin);
```

```html [Vue template]
<CreditCardView ref="card" height="150" :showPostalCode="false" @numberChanged="onNumber" />
```

```tsx [React]
import '@triniwiz/nativescript-stripe/react';

export function CardField() {
  return <creditCardView height={150} />;
}
```

```html [Svelte]
<script lang="ts">
  import '@triniwiz/nativescript-stripe/svelte';
</script>

<creditCardView height="150" />
```

:::

The Angular, Vue and XML element is `CreditCardView`. React and Svelte register it as `creditCardView`. The Vue entry point targets NativeScript-Vue 2. For Vue 3, register the element yourself (see [Frameworks](/guide/frameworks)).

### Standard Integration

::: warning Legacy
This wraps Stripe's Basic Integration (`STPPaymentContext` on iOS, `PaymentSession` on Android), which Stripe has deprecated in favor of PaymentSheet. Use it only for existing apps.
:::

Your backend has to provide an ephemeral key endpoint and a charge endpoint. You connect them through an `IStripeStandardBackendAPI` implementation.

```ts
import { Http, Page } from '@nativescript/core';
import { Stripe, StripePaymentIntentParams } from '@triniwiz/nativescript-stripe';
import {
  IStripeStandardBackendAPI,
  StripeStandardAddress,
  StripeStandardConfig,
  StripeStandardPaymentListener,
  StripeStandardPaymentSession,
  StripeStandardShippingMethod,
} from '@triniwiz/nativescript-stripe/standard';

const backend = 'https://api.example.com/';
const stripe = new Stripe('pk_test_...');

class Backend implements IStripeStandardBackendAPI {
  async createCustomerKey(apiVersion?: string): Promise<any> {
    const res = await Http.request({ url: `${backend}ephemeral_keys`, method: 'POST', content: `api_version=${apiVersion ?? ''}` });
    return res.content.toJSON();
  }

  async capturePayment(paymentMethodId: string, amount: number, shippingMethod?: StripeStandardShippingMethod, shippingAddress?: StripeStandardAddress): Promise<void> {
    const res = await Http.request({ url: `${backend}create_payment_intent`, method: 'POST', content: `amount=${amount}` });
    const { secret } = res.content.toJSON();
    const params = new StripePaymentIntentParams();
    params.clientSecret = secret;
    params.paymentMethodId = paymentMethodId;
    params.returnURL = 'myapp://stripe-redirect';
    await new Promise<void>((resolve, reject) => stripe.confirmPaymentIntent(params, (e) => (e ? reject(e) : resolve())));
  }
}

StripeStandardConfig.shared.backendAPI = new Backend();
StripeStandardConfig.shared.publishableKey = 'pk_test_...';
StripeStandardConfig.shared.companyName = 'Example, Inc.';
StripeStandardConfig.shared.appleMerchantID = 'merchant.com.example.app';

export function createSession(page: Page, listener: StripeStandardPaymentListener) {
  return new StripeStandardPaymentSession(page, 1999, 'usd', listener);
}
```

Then call `presentPaymentMethods()`, `presentShipping()` and `requestPayment()` on the session. The listener receives state changes through `onPaymentDataChanged`, `onPaymentSuccess`, `onUserCancelled` and `onError`.

## API

### Functions

Exported from `@triniwiz/nativescript-stripe`.

| Function | Returns | Description |
| --- | --- | --- |
| `init(apiKey: string)` | `void` | Set the publishable key and, on Android, prepare PaymentSheet. Call it before `Application.run`. |
| `handleOpenURL(url: NSURL)` | `boolean` | **iOS.** Forward a URL to `StripeAPI.handleStripeURLCallback`. Already wired into the app delegate. Android: returns `false`. |
| `handleContinueUserActivity(userActivity: NSUserActivity)` | `boolean` | **iOS.** Forward a universal link to Stripe. Already wired into the app delegate. Android: returns `false`. |

### Stripe

```ts
const stripe = new Stripe('pk_test_...');
const connected = new Stripe('pk_test_...', 'acct_...');
```

Every method reports through an `(error, result)` callback. `error` is `null` on success.

| Method | Callback result | Description |
| --- | --- | --- |
| `setStripeAccount(accountId: string)` | | Act on behalf of a Connect account. Same as passing it to the constructor. |
| `createCardToken(card: CardParams, cb)` | `Token` | Create a card token. |
| `createSource(card: CardParams, cb)` | `Source` | Create a card source. |
| `createPaymentMethod(card: CardParams, cb)` | `PaymentMethod` | Create a card PaymentMethod, using the card's address as billing details. |
| `retrievePaymentIntent(clientSecret: string, cb)` | `StripePaymentIntent` | Fetch a PaymentIntent. |
| `confirmPaymentIntent(params: StripePaymentIntentParams, cb)` | `StripePaymentIntent` | Confirm a PaymentIntent, presenting 3D Secure if required. |
| `confirmSetupIntent(paymentMethodId: string, clientSecret: string, cb)` | `StripeSetupIntent` | Confirm a SetupIntent with a payment method, presenting 3D Secure if required. |
| `authenticatePaymentIntent(clientSecret: string, returnUrl: string, cb)` | `StripePaymentIntent` | Handle the next action of a PaymentIntent your backend has confirmed. |
| `authenticateSetupIntent(clientSecret: string, returnUrl: string, cb)` | `StripeSetupIntent` | Handle the next action of a SetupIntent your backend has confirmed. |

::: info returnUrl on Android
On Android, `returnUrl` in `authenticate*` is accepted for parity and ignored. The return URL comes from the confirm params the intent was confirmed with. Android completes these flows in a Stripe activity and delivers the result through `activityResult`.
:::

### CreditCardView

Extends `View`.

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `showPostalCode` | `boolean` | `true` | Show the postal code field. |
| `isUSZipRequired` | `boolean` | `false` | Require a US ZIP code. iOS sets the field's country to `US`. |
| `cardParams` | `CardParams` (read-only) | | The entered card. On Android it is `null` while the input is incomplete or invalid. |
| `ios` / `android` | | | The native `STPPaymentCardTextField` / `CardMultilineWidget`. |

| Event | Event data | Description |
| --- | --- | --- |
| `numberChanged` | `NumberChangedEvent` (`number: string`) | The card number changed. |
| `expMonthChanged` | `ExpMonthChangedEvent` (`expMonth: number`) | The expiry month changed. |
| `expYearChanged` | `ExpYearChangedEvent` (`expYear: number`) | The expiry year changed. |
| `cvcChanged` | `CVCChangedEvent` (`cvc: string`) | The CVC changed. |
| `postalCodeChanged` | `PostalCodeChangedEvent` (`postalCode: string`) | The postal code changed. |

The event names are also available as static fields: `CreditCardView.numberChangedEvent`, `expMonthChangedEvent`, `expYearChangedEvent`, `cvcChangedEvent` and `postalCodeChangedEvent`.

### CardParams

```ts
new CardParams();
new CardParams('4242424242424242', 12, 2030, '123');
```

| Property | Type |
| --- | --- |
| `number` | `string` |
| `expMonth` | `number` |
| `expYear` | `number` |
| `cvc` | `string` |
| `name` | `string` |
| `currency` | `string` |
| `address` | `Address` |
| `native` | `STPCardParams` / `com.stripe.android.model.CardParams` (read-only) |

### StripePaymentIntentParams

| Property | Type | Description |
| --- | --- | --- |
| `clientSecret` | `string` | The PaymentIntent client secret. |
| `paymentMethodId` | `string` | Confirm with an existing PaymentMethod. |
| `sourceId` | `string` | Confirm with an existing Source. |
| `returnURL` | `string` | URL that opens your app after a redirect. |
| `native` | (read-only) | The native confirm params. |
| `savePaymentMethod` | `boolean` | Android only. Save the payment method to the customer when confirming. Defaults to `false`. |
| `paymentMethodParams` | `any` | iOS only. A native `STPPaymentMethodParams`. |
| `sourceParams` | `any` | iOS only. A native `STPSourceParams`. |

### StripeSetupIntentParams

`new StripeSetupIntentParams(paymentMethodId: string, clientSecret: string)`. Exposes `native`.

### StripePaymentIntent and StripeSetupIntent

Both share these read-only properties:

| Property | Type | Description |
| --- | --- | --- |
| `id` | `string` | |
| `clientSecret` | `string` | |
| `description` | `string` | |
| `status` | `StripeRedirectState` | `NotStarted` (0), `InProgress` (1), `Cancelled` (2), `Completed` (3) |
| `StripePaymentIntentStatus` | `'requires_payment_method'`, `'requires_confirmation'`, `'requires_action'`, `'processing'`, `'succeeded'`, `'requires_capture'` or `'canceled'`. |
| `requiresAction` | `boolean` | `status === 'requires_action'`. |
| `requiresConfirmation` | `boolean` | `status === 'requires_confirmation'`. |
| `requiresCapture` | `boolean` | `status === 'requires_capture'`. Always `false` for SetupIntents on iOS. |
| `isSuccess` | `boolean` | `status === 'succeeded'`. |
| `native` | | The native intent. |

`StripePaymentIntent` adds `amount: number` (smallest currency unit), `currency: string`, `created: Date` and `captureMethod: 'manual' | 'automatic'`, plus the statics `fromNative(native)` and `fromApi(json)`, which builds an intent from a PaymentIntent JSON object returned by your backend. `StripeSetupIntent` adds `paymentMethodId: string` and the static `fromNative(native)`.

### PaymentMethod

| Property | Type |
| --- | --- |
| `id` | `string` |
| `created` | `Date` |
| `type` | `PaymentMethodType` |
| `billingDetails` | `object` (native billing details) |
| `card` | `PaymentMethodCard` |
| `customerId` | `string` |
| `metadata` | `{ [key: string]: string }` (iOS; always empty on Android, where the SDK doesn't expose it) |
| `native` | native payment method |

`PaymentMethodCard` has `brand` (`CardBrand`), `country`, `expMonth`, `expYear`, `fingerprint`, `funding`, `last4`, `checks` (`addressLine1Check`, `addressPostalCodeCheck`, `cvcCheck`, each a `PaymentMethodCardCheckResult`), `networks` (`available: string[]`, `preferred: string`), `threeDSecureUsage` (`supported: boolean`) and `wallet`.

`PaymentMethodCardWallet` has `type` (`PaymentMethodCardWalletType`) and the detail object for that wallet: `masterpass` and `visaCheckout` (`billingAddress`, `shippingAddress`, `email`, `name`; Visa Checkout also has `dynamicLast4`), and, **on Android only**, `amex`, `applePay`, `googlePay` and `samsungPay` (`dynamicLast4`). Only the field that matches `type` is set. `PaymentMethodAddress` has `city`, `country`, `line1`, `line2`, `postalCode` and `state`.

### Token, Card, BankAccount, Address

- `Token`: `id`, `created: Date`, `liveMode: boolean`, `card: Card`, `bankAccount: BankAccount`, `ios`, `android`.
- `Card`: `brand: CardBrand`, `last4`, `dynamicLast4`, `funding: CardFunding`, `country`, `currency`, `fingerprint`, `name`, `address: Address`, `native`. The static `Card.cardImage(brand: CardBrand)` returns the brand logo as a `UIImage` / `Bitmap`, which can be used as an `Image` source.
- `BankAccount`: `accountHolderName`, `accountHolderType` (`'individual' | 'company'`), `bankName`, `country`, `currency`, `fingerprint`, `last4`, `metadata`, `routingNumber`, `status` (`BankAccountStatus`).
- `Address`: `name`, `email`, `phone`, `line1`, `line2`, `city`, `state`, `postalCode`, `country`, `ios`, `android`.

### Source

`Source` is returned by `createSource`. Its read-only properties are `id`, `amount`, `currency`, `clientSecret`, `created`, `liveMode`, `status` (`SourceStatus`), `type` (`SourceType`), `usage` (`SourceUsage`), `flow` (`SourceFlow`), `metaData`, `details`, `apiResponse`, `owner`, `receiver`, `redirect`, `verification`, `cardDetails`, `klarnaDetails`, `sepaDebitDetails` and `weChatPayDetails`, plus `ios` / `android`.

| Detail object | Properties |
| --- | --- |
| `SourceCardDetails` | `brand`, `country`, `expMonth`, `expYear`, `funding` (`CardFundingType`), `last4`, `dynamicLast4`, `isApplePayCard`, `threeDSecureUsage` (`SourceCard3DSecureStatus`) |
| `SourceOwner` | `name`, `email`, `phone`, `address`, `verifiedName`, `verifiedEmail`, `verifiedPhone`, `verifiedAddress` |
| `SourceReceiver` | `address`, `amountCharged`, `amountReceived`, `amountReturned`, `apiResponse` |
| `SourceRedirect` | `url`, `returnURL`, `status` (`SourceRedirectStatus`), `apiResponse` |
| `SourceVerification` | `attemptsRemaining`, `status` (`SourceVerificationStatus`), `apiResponse` |
| `SourceKlarnaDetails` | `clientToken`, `purchaseCountry` |
| `SourceSEPADebitDetails` | `bankCode`, `country`, `fingerprint`, `last4`, `mandateReference`, `mandateURL`, `apiResponse` |
| `SourceWeChatPayDetails` | `weChatAppURL`, `apiResponse` |

### StripeRedirectSession (iOS only)

Wraps `STPRedirectContext` for a PaymentIntent that needs a redirect. On Android, `confirmPaymentIntent` carries out the redirect itself.

| Member | Description |
| --- | --- |
| `new StripeRedirectSession(paymentIntent: StripePaymentIntent, cb: (error: Error, clientSecret: string) => void)` | Create the session. `cb` fires when the redirect finishes or fails. |
| `startRedirectFlow(view?: View)` | Start the redirect, presenting from `view`'s view controller (defaults to the current page). |
| `cancel()` | Cancel the redirect. |
| `state` | `StripeRedirectState`: `NotStarted` (0), `InProgress` (1), `Cancelled` (2) or `Completed` (3). |

### StripeThreeDSUICustomization

`StripeThreeDSUICustomization.init()` applies the default 3DS2 UI configuration with a 5-minute timeout to the Android SDK. On iOS it does nothing.

### PaymentSheet

Import from `@triniwiz/nativescript-stripe/paymentSheet`.

| Method | Returns | Description |
| --- | --- | --- |
| `presentWithPaymentIntent(clientSecret: string, config?: Configuration)` | `Promise<void>` | Show the sheet for a PaymentIntent. Resolves on completion, rejects with `Error('cancelled')` if the user closes the sheet, and rejects with the Stripe error (`error.native` holds the native error) if the payment fails. |
| `presentWithSetupIntent(clientSecret: string, config?: Configuration)` | `Promise<void>` | Same, for a SetupIntent. |

#### Configuration

The `Configuration` interface and its nested types (`CustomerConfiguration`, `ApplePayConfiguration`, `GooglePayConfiguration`, `DefaultBillingDetails`, `DefaultBillingDetailsAddress`) are exported from `@triniwiz/nativescript-stripe/paymentSheet`.

| Property | Type | Platform | Description |
| --- | --- | --- | --- |
| `merchantDisplayName` | `string` | both | Name shown in the sheet. Android defaults to the app label. |
| `allowsDelayedPaymentMethods` | `boolean` | both | Allow payment methods that complete later (for example SEPA Debit). Defaults to `false`. |
| `customerConfig` | `{ id: string; ephemeralKey: string }` | both | Customer and ephemeral key secret, for saved payment methods. |
| `defaultBillingDetails` | `{ email?, name?, phone?, address?: { city?, country?, line1?, line2?, postalCode?, state? } }` | both | Prefilled billing details. |
| `primaryButtonColor` | `Color \| string` | both | Color of the pay button. |
| `applePayConfig` | `{ merchantId: string; merchantCountryCode: string }` | iOS | Turns on Apple Pay. |
| `googlePayConfig` | `{ environment: 'prod' \| 'test'; countryCode: string; currencyCode?: string }` | Android | Turns on Google Pay. |
| `returnURL` | `string` | iOS | Return URL for redirect-based payment methods. |
| `style` | `'auto' \| 'dark' \| 'light'` | iOS | Appearance. Defaults to `'auto'`. |

### Standard Integration

Import from `@triniwiz/nativescript-stripe/standard`.

#### StripeStandardConfig

A singleton: `StripeStandardConfig.shared`.

| Property | Type | Description |
| --- | --- | --- |
| `backendAPI` | `IStripeStandardBackendAPI` | Your backend adapter. Required. |
| `publishableKey` | `string` | Required. |
| `companyName` | `string` | Shown in the payment UI and Apple Pay. |
| `appleMerchantID` | `string` | iOS. Turns on Apple Pay when `allowedPaymentMethodTypes` contains `'applePay'`. |
| `requiredBillingAddressFields` | `StripeStandardBillingAddressFields` | `None` (0), `Zip` (1), `Full` (2) or `Name` (3). Used on iOS. |
| `requiredShippingAddressFields` | `StripeStandardShippingAddressField[]` | Any of `'name'`, `'address'`, `'phone'`, `'email'`. If empty, shipping isn't requested. |
| `allowedPaymentMethodTypes` | `StripeStandardPaymentMethodType[]` | `'card'`, `'applePay'` (iOS), `'fpx'`. iOS default: card and Apple Pay. Android default: card. |
| `enableCardScanning` | `boolean` | iOS. Turns on card scanning with the camera. |
| `stripeAccountId` | `string` | Connect account to act as. |
| `createCardSources` | `any` | Declared, but not used by either implementation. |
| `native` | | iOS: `STPPaymentConfiguration`. Android: the built `PaymentSessionConfig`. |
| `nativeBuilder` | | Android only. The `PaymentSessionConfig.Builder`. |
| `initPaymentConfiguration()` | | Android only. Initializes `PaymentConfiguration` with the key and account. |

#### StripeStandardPaymentSession

`new StripeStandardPaymentSession(page: Page, amount: number, currency: string, listener: StripeStandardPaymentListener, prefilledAddress?: Address)`

| Member | Description |
| --- | --- |
| `presentPaymentMethods()` | Show the payment method picker. |
| `presentShipping()` | Show the shipping address and method screens. |
| `requestPayment()` | Calls `backendAPI.capturePayment` with the selected payment method ID, the amount (plus shipping on Android), the shipping method and the address. |
| `amount` | Cart total in the smallest currency unit. |
| `currency` | Currency code. |
| `isPaymentReady` | Whether a payment can be requested. |
| `loading`, `paymentInProgress` | State flags. |
| `selectedPaymentMethod`, `selectedShippingMethod`, `shippingAddress` | Current selections. |
| `customerSession` | The underlying `StripeStandardCustomerSession`, which fetches the ephemeral key through `backendAPI.createCustomerKey`. |

#### IStripeStandardBackendAPI

| Method | Description |
| --- | --- |
| `createCustomerKey(apiVersion?: string): Promise<any>` | Return the ephemeral key JSON from your backend. |
| `capturePayment(paymentMethodId: string, amount: number, shippingMethod?, shippingAddress?): Promise<void>` | Charge the payment method. Resolve on success and reject with a displayable message on failure. |

#### StripeStandardPaymentListener

| Method | Description |
| --- | --- |
| `onCommunicatingStateChanged(isCommunicating: boolean)` | Network activity started or stopped. |
| `onPaymentDataChanged(data: StripeStandardPaymentData)` | `isReadyToCharge`, `paymentMethod`, `shippingInfo` or `shippingAddress` changed. |
| `onPaymentSuccess()` | `capturePayment` resolved. |
| `onUserCancelled()` | The user backed out. |
| `onError(errorCode: number, message: string)` | Something failed. |
| `provideShippingMethods(address): StripeStandardShippingMethods` | Return `{ shippingMethods, selectedShippingMethod }` for an address. |
| `provideShippingInformationValidation(address): boolean` | Whether you can ship to the address. |
| `provideShippingInformationValidationErrorMessage(address): string` | Error text when validation fails. |

`StripeStandardShippingMethod` is `{ amount, label, detail, identifier, currency }`. `StripeStandardAddress` has `name`, `line1`, `line2`, `city`, `state`, `postalCode`, `country`, `phone` and `email`. `StripeStandardPaymentMethod` has `label`, `image`, `templateImage`, and optionally `type`, `stripeID` and `brand`.

### Enums

All of these enums are exported from `@triniwiz/nativescript-stripe` and are available at runtime. `StripeStandardBillingAddressFields`, `StripeStandardShippingAddressField` and `StripeStandardPaymentMethodType` are exported from `@triniwiz/nativescript-stripe/standard`.

| Enum | Values |
| --- | --- |
| `CardBrand` | `'amex'`, `'discover'`, `'jcb'`, `'diners'`, `'visa'`, `'mastercard'`, `'unionpay'`, `'unknown'` |
| `CardFunding` | `'credit'`, `'debit'`, `'prepaid'`, `'unknown'` |
| `CardFundingType` | `'debit'`, `'credit'`, `'prepaid'`, `'other'` |
| `PaymentMethodType` | `'card'`, `'cardPresent'`, `'fpx'`, `'ideal'`, `'sepaDebit'`, `'auBecsDebit'`, `'bacsDebit'`, `'sofort'`, `'p24'`, `'bancontact'`, `'giropay'`, `'eps'`, `'oxxo'`, `'alipay'`, `'grabPay'`, `'payPal'`, `'unknown'` |
| `PaymentMethodCardCheckResult` | `'pass'`, `'failed'`, `'unavailable'`, `'unchecked'`, `'unknown'` |
| `PaymentMethodCardWalletType` | `'amexExpressCheckout'`, `'applePay'`, `'googlePay'`, `'masterpass'`, `'samsungPay'`, `'visaCheckout'`, `'unknown'` |
| `CaptureMethod` | `'automatic'`, `'manual'` |
| `StripeRedirectState` | `NotStarted` (0), `InProgress` (1), `Cancelled` (2), `Completed` (3) |
| `StripePaymentIntentStatus` | `'requires_payment_method'`, `'requires_confirmation'`, `'requires_action'`, `'processing'`, `'succeeded'`, `'requires_capture'`, `'canceled'` |
| `SourceType` | `'bancontact'`, `'card'`, `'giropay'`, `'ideal'`, `'sepaDebit'`, `'sofort'`, `'threeDSecure'`, `'alipay'`, `'p24'`, `'eps'`, `'multibanco'`, `'wechatPay'`, `'klarna'`, `'unknown'` |
| `SourceStatus` | `'canceled'`, `'chargeable'`, `'consumed'`, `'failed'`, `'pending'` |
| `SourceFlow` | `'redirect'`, `'receiver'`, `'codeVerification'`, `'none'` |
| `SourceUsage` | `'reusable'`, `'singleUse'`, `'unknown'` |
| `SourceRedirectStatus` | `'pending'`, `'succeeded'`, `'failed'`, `'notRequired'`, `'unknown'` |
| `SourceVerificationStatus` | `'pending'`, `'succeeded'`, `'failed'`, `'unknown'` |
| `SourceCard3DSecureStatus` | `'required'`, `'optional'`, `'notSupported'`, `'recommended'`, `'unknown'` |
| `BankAccountHolderType` | `'individual'`, `'company'` |
| `BankAccountStatus` | `'new'`, `'validated'`, `'verified'`, `'verificationFailed'`, `'errored'` |

## Platform notes

- **Android PaymentSheet**: `applePayConfig`, `returnURL` and `style` are ignored.
- **`Address`**: build one with `new Address()` and assign it to `cardParams.address`, or edit `cardParams.address` in place. On both platforms the address is sent with the card.
- **`StripeRedirectSession`** is iOS only. **`PaymentMethodCardWallet.amex` / `applePay` / `googlePay` / `samsungPay`** are Android only. **`StripeThreeDSUICustomization.init()`** only has an effect on Android.
- `SourceType.Sofor` and `SourceUsage.SingleUser` are deprecated aliases that keep the old misspelled values (`'sofor'`, `'singleUser'`). Sources now report `SourceType.Sofort` (`'sofort'`) and `SourceUsage.SingleUse` (`'singleUse'`).

::: info
The `Address` handling, the root enum and class exports, the corrected `SourceType` / `SourceUsage` values, `PaymentMethod.metadata`, and numeric `expMonthChanged` / `expYearChanged` values on Android are available since the next release (after 9.0.1).
:::
