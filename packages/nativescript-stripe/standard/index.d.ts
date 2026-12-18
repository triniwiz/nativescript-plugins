import { Page } from "@nativescript/core";
import {
  IStripeStandardBackendAPI,
  IStripeStandardConfig,
  StripeStandardAddress,
  StripeStandardBillingAddressFields,
  StripeStandardPaymentListener,
  StripeStandardPaymentMethod,
  StripeStandardShippingAddressField,
  StripeStandardShippingMethod,
  StripeStandardShippingMethods,
  StripeStandardPaymentData,
  StripeStandardPaymentMethodType
} from "./common";
import { Address } from '../';

export {
  IStripeStandardBackendAPI,
  StripeStandardAddress,
  StripeStandardBillingAddressFields,
  StripeStandardPaymentListener,
  StripeStandardPaymentMethod,
  StripeStandardShippingAddressField,
  StripeStandardShippingMethod,
  StripeStandardShippingMethods,
  StripeStandardPaymentData,
  StripeStandardPaymentMethodType
}

export declare class StripeStandardConfig implements IStripeStandardConfig {
  backendAPI: IStripeStandardBackendAPI;
  publishableKey: string;
  appleMerchantID: string;
  companyName: string;
  requiredBillingAddressFields: StripeStandardBillingAddressFields;
  requiredShippingAddressFields: StripeStandardShippingAddressField[];
  createCardSources: any;
  allowedPaymentMethodTypes: StripeStandardPaymentMethodType[];
  /** iOS only. */
  enableCardScanning: boolean;
  stripeAccountId: string;
  private static _instance;
  private _paymentConfigurationInitiated;

  /** iOS: `STPPaymentConfiguration`. Android: `PaymentSessionConfig`. */
  get native(): any;

  /** Android only. */
  get nativeBuilder(): com.stripe.android.PaymentSessionConfig.Builder;

  /** Android only. */
  initPaymentConfiguration(): void;

  static get shared(): StripeStandardConfig;
}

export declare class StripeStandardCustomerSession {
  native: any;

  constructor();

  /** Android only. */
  public getInstance(shouldPrefetchEphemeralKey?: boolean): Promise<void>;

  private static get context();
}

export declare class StripeStandardPaymentSession {
  customerSession: StripeStandardCustomerSession;
  currency: string;
  listener: StripeStandardPaymentListener;
  native: any;
  selectedPaymentMethod: StripeStandardPaymentMethod;
  selectedShippingMethod: StripeStandardShippingMethod;
  shippingAddress: StripeStandardAddress;
  loading: boolean;
  paymentInProgress: boolean;
  private receiver;
  private _activityResultListener;

  constructor(_page: Page, amount: number, currency: string, listener: StripeStandardPaymentListener, prefilledAddress?: Address | StripeStandardAddress);

  get amount(): number;

  get isPaymentReady(): boolean;

  requestPayment(): void;

  presentPaymentMethods(): void;

  presentShipping(): void;
}
