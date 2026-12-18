import { Color } from "@nativescript/core";

export interface Configuration {
    merchantDisplayName?: string;
    customerConfig?: CustomerConfiguration;
    applePayConfig?: ApplePayConfiguration;
    allowsDelayedPaymentMethods?: boolean;
    googlePayConfig?: GooglePayConfiguration;
    defaultBillingDetails?: DefaultBillingDetails;
    returnURL?: string;
    primaryButtonColor?: Color | string;
    style?: 'auto' | 'dark' | 'light';
}

export interface CustomerConfiguration {
    id: string;
    ephemeralKey: string;
}

export interface ApplePayConfiguration {
    merchantId: string;
    merchantCountryCode: string;
}

export interface GooglePayConfiguration {
    environment: 'prod' | 'test';
    countryCode: string;
    currencyCode?: string;
}

export interface DefaultBillingDetails {
    email?: string;
    name?: string;
    phone?: string;
    address?: DefaultBillingDetailsAddress;
}

export interface DefaultBillingDetailsAddress {
    city?: string;
    country?: string;
    line1?: string;
    line2?: string;
    postalCode?: string;
    state?: string;
}

export class PaymentSheet {
    static _init(context);
    static presentWithSetupIntent(setupIntent: string, config?: Configuration): Promise<void>;
    static presentWithPaymentIntent(paymentIntent: string, config?: Configuration): Promise<void>;
}