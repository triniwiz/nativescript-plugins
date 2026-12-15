import { EventName, ProfileAttributeKey } from './common';

export { EventName, ProfileAttributeKey } from './common';

export interface Location {
	latitude?: number;
	longitude?: number;
	city?: string;
	region?: string;
	country?: string;
	zip?: string;
	address1?: string;
	address2?: string;
	timezone?: string;
}

export interface Profile {
	email?: string;
	externalId?: string;
	phoneNumber?: string;
	/** Android only. The iOS SDK manages the anonymous ID itself. */
	anonymousId?: string;
	firstName?: string;
	lastName?: string;
	organization?: string;
	title?: string;
	image?: string;
	location?: Location;
	/** Extra profile properties. Keys that match a `ProfileAttributeKey` value set that attribute; other keys are custom properties. */
	properties?: { [key: string]: any };
}

export class Klaviyo {
	static initialize(key: string);

	/** Android only. Pass an `android.content.Intent`, or an event object with an `intent` property. */
	static handleIntent(value: any): void;

	/** iOS only. Pass a `UNNotificationResponse`. Always returns `false` on Android. */
	static handleNotification(message: any, deepLink?: (url: string) => void): boolean;

	static registerForInAppForms();

	static setPushToken(token: string);

	static getPushToken(): string;

	static setEmail(email: string);

	static getEmail(): string;

	static setExternalId(externalId: string);

	static getExternalId(): string;

	static setPhoneNumber(phoneNumber: string);

	static getPhoneNumber(): string;

	static setProfile(value: Profile);

	static resetProfile();

	static setProfileAttribute(key: ProfileAttributeKey, value: string, customKey?: string);

	static createEvent(event: { name: EventName | 'Opened App' | 'Viewed Product' | 'Added to Cart' | 'Started Checkout' | (string & {}); properties?: { [key: string]: any }; value?: number }): void;
}
