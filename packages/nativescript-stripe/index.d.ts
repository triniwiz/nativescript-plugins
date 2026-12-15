import {
	BankAccountHolderType,
	BankAccountStatus,
	CaptureMethod,
	CardBrand,
	CardFunding,
	CardFundingType,
	CardMultilineWidgetBase,
	CreditCardViewBase,
	IAddress,
	IBankAccount,
	ICard,
	ICardParams,
	IPaymentMethodAddress,
	IPaymentMethodCard,
	IPaymentMethodCardChecks,
	IPaymentMethodCardNetworks,
	IPaymentMethodCardWallet,
	IPaymentMethodCardWalletAmexExpressCheckout,
	IPaymentMethodCardWalletApplePay,
	IPaymentMethodCardWalletMasterpass,
	IPaymentMethodCardWalletVisaCheckout,
	IPaymentMethodThreeDSecureUsage,
	ISource,
	ISourceCardDetails,
	ISourceKlarnaDetails,
	ISourceOwner,
	ISourceReceiver,
	ISourceRedirect,
	ISourceSEPADebitDetails,
	ISourceVerification,
	ISourceWeChatPayDetails,
	IToken,
	PaymentMethodCardCheckResult,
	PaymentMethodCardWalletType,
	IPaymentMethod,
	PaymentMethodType,
	SourceCard3DSecureStatus,
	SourceFlow,
	SourceRedirectStatus,
	SourceStatus,
	SourceType,
	SourceUsage,
	SourceVerificationStatus,
	IStripePaymentIntent,
	StripePaymentIntentStatus,
	IPaymentMethodCardWalletGooglePay,
	IPaymentMethodCardWalletSamsungPay,
	StripeRedirectState,
} from './common';

export {
	BankAccountHolderType,
	BankAccountStatus,
	CaptureMethod,
	CardBrand,
	CardFunding,
	CardFundingType,
	PaymentMethodCardCheckResult,
	PaymentMethodCardWalletType,
	PaymentMethodType,
	SourceCard3DSecureStatus,
	SourceFlow,
	SourceRedirectStatus,
	SourceStatus,
	SourceType,
	SourceUsage,
	SourceVerificationStatus,
	StripePaymentIntentStatus,
	StripeRedirectState,
} from './common';
export * from './source';
export * from './paymentMethod';
import { Source } from './source';
import { PaymentMethodCard } from './paymentMethod';

export { init } from './utils';
import { EventData, View } from '@nativescript/core';

export function handleOpenURL(url: any): boolean;

export function handleContinueUserActivity(userActivity: any): boolean;

export declare class StripeThreeDSUICustomization {
	public static init();
}

export declare class Address implements IAddress {
	readonly ios: any;
	readonly android: any;
	email: string;
	name: string;
	phone: string;
	country: string;
	postalCode: string;
	state: string;
	line1: string;
	line2: string;
	city: string;

	constructor();
}

export declare class Card implements ICard {
	readonly android: any;
	readonly ios: any;
	readonly name: string;
	readonly currency: string;
	readonly last4: string;
	readonly brand: CardBrand;
	readonly fingerprint: string;
	readonly funding: CardFunding;
	readonly country: string;
	readonly dynamicLast4: string;
	readonly native;

	get address(): Address;

	/**
	 * Returns an image for a card given its brand.
	 * The returned value can be used as [src] in an Image tag.
	 */
	static cardImage(brand: CardBrand): any;
}

export declare class BankAccount implements IBankAccount {
	readonly accountHolderName: string;
	readonly accountHolderType: BankAccountHolderType;
	readonly bankName: string;
	readonly country: string;
	readonly currency: string;
	readonly fingerprint: string;
	readonly last4: string;
	readonly metadata: Readonly<{}>;
	readonly routingNumber: string;
	readonly status: BankAccountStatus;
}

export declare class Token implements IToken {
	bankAccount: BankAccount;
	card: Card;
	created: Date;
	id: string;
	ios: any;
	android: any;
	liveMode: boolean;
}

export declare class Stripe {
	constructor(apiKey: string, stripeAccountId?: string);

	setStripeAccount(accountId: string): void;

	private get stripe();

	createCardToken(card: CardParams, cb: (error: Error, token: Token) => void): void;

	createSource(card: CardParams, cb: (error: Error, source: Source) => void): void;

	createPaymentMethod(card: CardParams, cb: (error: Error, pm: PaymentMethod) => void): void;

	retrievePaymentIntent(clientSecret: string, cb: (error: Error, pm: StripePaymentIntent) => void): void;

	confirmSetupIntent(paymentMethodId: string, clientSecret: string, cb: (error: Error, pm: StripeSetupIntent) => void): void;

	authenticateSetupIntent(clientSecret: string, returnUrl: string, cb: (error: Error, pm: StripeSetupIntent) => void): void;

	confirmPaymentIntent(piParams: StripePaymentIntentParams, cb: (error: Error, pm: StripePaymentIntent) => void): void;

	authenticatePaymentIntent(clientSecret: string, returnUrl: string, cb: (error: Error, pm: StripePaymentIntent) => void): void;
}

export declare class CardParams implements ICardParams {
	readonly native: any;

	constructor();
	constructor(params: STPCardParams);
	constructor(number: string, expMonth: number, expYear: number, cvc: string);

	address: Address;
	name: string;
	currency: string;
	number: string;
	expMonth: number;
	expYear: number;
	cvc: string;
}

export interface NumberChangedEvent extends EventData {
	number: string;
}

export interface ExpMonthChangedEvent extends EventData {
	expMonth: number;
}

export interface ExpYearChangedEvent extends EventData {
	expYear: number;
}

export interface CVCChangedEvent extends EventData {
	cvc: string;
}

export interface PostalCodeChangedEvent extends EventData {
	postalCode: string;
}

export declare class CreditCardView extends CreditCardViewBase {
	readonly android: any;
	readonly cardParams: CardParams;
	showPostalCode: boolean;
	isUSZipRequired: boolean;

	on(event: string, callback: (args: EventData) => void, thisArg?: any);
	on(event: 'numberChanged', callback: (args: NumberChangedEvent) => void, thisArg?: any);
	on(event: 'expMonthChanged', callback: (args: ExpMonthChangedEvent) => void, thisArg?: any);
	on(event: 'expYearChanged', callback: (args: ExpYearChangedEvent) => void, thisArg?: any);
	on(event: 'cvcChanged', callback: (args: CVCChangedEvent) => void, thisArg?: any);
	on(event: 'postalCodeChanged', callback: (args: PostalCodeChangedEvent) => void, thisArg?: any);
}

export declare class PaymentMethod implements IPaymentMethod {
	readonly native: any;
	readonly id: string;
	readonly created: Date;
	readonly type: PaymentMethodType;
	readonly billingDetails: object;
	readonly card: PaymentMethodCard;
	readonly customerId: string;
	/** iOS only. The Android SDK doesn't expose PaymentMethod metadata; it is an empty object there. */
	readonly metadata: Readonly<{ [key: string]: string }>;
}

declare class StripeIntent {
	native: any;

	get id(): string;

	get clientSecret(): string;

	get description(): string;

	get status(): StripePaymentIntentStatus;

	get requiresAction(): boolean;

	get isSuccess(): boolean;

	get requiresConfirmation(): boolean;

	get requiresCapture(): boolean;
}

export declare class StripePaymentIntent extends StripeIntent implements IStripePaymentIntent {
	native: any;

	static fromNative(native: any): StripePaymentIntent;

	static fromApi(json: any): StripePaymentIntent;

	get amount(): number;

	get created(): Date;

	get currency(): string;

	get captureMethod(): CaptureMethod;
}

export declare class StripePaymentIntentParams {
	clientSecret: any;
	paymentMethodId: string;
	sourceId: string;
	returnURL: string;
	/** Android only. Save the payment method to the customer when confirming. */
	savePaymentMethod?: boolean;
	/** iOS only. A native `STPPaymentMethodParams`. */
	paymentMethodParams?: any;
	/** iOS only. A native `STPSourceParams`. */
	sourceParams?: any;

	get native(): any;
}

export declare class StripeSetupIntentParams {
	native: any;

	constructor(paymentMethodId: string, clientSecret: string);
}

export declare class StripeSetupIntent extends StripeIntent {
	native: any;

	static fromNative(native: any): StripeSetupIntent;

	get paymentMethodId(): string;
}

/**
 * iOS only. On Android a redirect is carried out by `confirmPaymentIntent`,
 * which hands the flow to an activity and reports the result through its
 * callback.
 */
export declare class StripeRedirectSession {
	native: any;
	readonly state: StripeRedirectState;

	constructor(paymentIntent: StripePaymentIntent, cb: (error: Error, clientSecret: string) => void);

	startRedirectFlow(view?: View): void;

	cancel(): void;
}
