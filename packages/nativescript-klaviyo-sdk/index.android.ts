import { AndroidActivityNewIntentEventData, Application, Utils } from '@nativescript/core';
import { EventName, ProfileAttributeKey } from './common';

export { EventName, ProfileAttributeKey } from './common';
import { Profile } from '.';
declare const io: any, com: any;
export class Klaviyo {
	static initialize(key: string) {
		com.klaviyo.analytics.Klaviyo.INSTANCE.initialize(key, Utils.android.getApplicationContext());
	}

	static handleIntent(value) {
		if (value?.intent) {
			com.klaviyo.analytics.Klaviyo.INSTANCE.handlePush(value.intent);
		} else {
			com.klaviyo.analytics.Klaviyo.INSTANCE.handlePush(value);
		}
	}

	static handleNotification(message, deepLink?: (string) => void): boolean {
		return false;
	}

	static registerForInAppForms() {
		io.github.triniwiz.plugins.klaviyo.Klaviyo.registerForInAppForms();
	}

	static setPushToken(token: string) {
		com.klaviyo.analytics.Klaviyo.INSTANCE.setPushToken(token);
	}

	static getPushToken() {
		return com.klaviyo.analytics.Klaviyo.INSTANCE.getPushToken();
	}

	static setEmail(email: string) {
		com.klaviyo.analytics.Klaviyo.INSTANCE.setEmail(email);
	}
	static getEmail() {
		return com.klaviyo.analytics.Klaviyo.INSTANCE.getEmail();
	}

	static setExternalId(externalId: string) {
		com.klaviyo.analytics.Klaviyo.INSTANCE.setExternalId(externalId);
	}

	static getExternalId() {
		return com.klaviyo.analytics.Klaviyo.INSTANCE.getExternalId();
	}

	static setPhoneNumber(phoneNumber: string) {
		com.klaviyo.analytics.Klaviyo.INSTANCE.setPhoneNumber(phoneNumber);
	}

	static getPhoneNumber() {
		return com.klaviyo.analytics.Klaviyo.INSTANCE.getPhoneNumber();
	}

	static setProfile(value: Profile) {
		const profile = new com.klaviyo.analytics.model.Profile(value.externalId ?? null, value.email ?? null, value.phoneNumber ?? null, new java.util.HashMap<any, any>());
		setProfileProperty(profile, ProfileAttributeKey.FIRST_NAME, value.firstName);
		setProfileProperty(profile, ProfileAttributeKey.LAST_NAME, value.lastName);
		setProfileProperty(profile, ProfileAttributeKey.ORGANIZATION, value.organization);
		setProfileProperty(profile, ProfileAttributeKey.TITLE, value.title);
		setProfileProperty(profile, ProfileAttributeKey.IMAGE, value.image);

		const location = value.location;
		if (location) {
			setProfileProperty(profile, ProfileAttributeKey.ADDRESS1, location.address1);
			setProfileProperty(profile, ProfileAttributeKey.ADDRESS2, location.address2);
			setProfileProperty(profile, ProfileAttributeKey.CITY, location.city);
			setProfileProperty(profile, ProfileAttributeKey.REGION, location.region);
			setProfileProperty(profile, ProfileAttributeKey.COUNTRY, location.country);
			setProfileProperty(profile, ProfileAttributeKey.ZIP, location.zip);
			setProfileProperty(profile, ProfileAttributeKey.TIMEZONE, location.timezone);
			setProfileProperty(profile, ProfileAttributeKey.LATITUDE, location.latitude);
			setProfileProperty(profile, ProfileAttributeKey.LONGITUDE, location.longitude);
		}

		if (value.properties) {
			const keys = Object.keys(value.properties);
			for (let i = 0; i < keys.length; i++) {
				const key = keys[i];
				const propValue = value.properties[key];
				if (propValue === undefined || propValue === null) {
					continue;
				}
				const nativeKey = PROFILE_PROPERTY_KEYS.has(key) ? toProfileKey(key as ProfileAttributeKey) : null;
				if (nativeKey) {
					profile.setProperty(nativeKey, toSerializable(propValue));
				} else {
					profile.setProperty(key, toSerializable(propValue));
				}
			}
		}

		if (value.anonymousId) {
			profile.setAnonymousId(value.anonymousId);
		}
		com.klaviyo.analytics.Klaviyo.INSTANCE.setProfile(profile);
	}

	static resetProfile() {
		com.klaviyo.analytics.Klaviyo.INSTANCE.resetProfile();
	}

	static setProfileAttribute(key: ProfileAttributeKey, value: string, customKey?: string) {
		const nativeKey = toProfileKey(key, customKey);
		if (!nativeKey) {
			return;
		}
		com.klaviyo.analytics.Klaviyo.INSTANCE.setProfileAttribute(nativeKey, Utils.dataSerialize(value, true));
	}

	static createEvent(event: { name: EventName | (string & {}); properties?: { [key: string]: any }; value?: number }, properties?: { [key: string]: any }, value?: number) {
		let name: com.klaviyo.analytics.model.EventMetric;
		switch (event.name) {
			case EventName.ADDED_TO_CART:
				name = com.klaviyo.analytics.model.EventMetric.ADDED_TO_CART.INSTANCE;
				break;
			case EventName.OPENED_APP:
				name = com.klaviyo.analytics.model.EventMetric.OPENED_APP.INSTANCE;
				break;
			case EventName.STARTED_CHECKOUT:
				name = com.klaviyo.analytics.model.EventMetric.STARTED_CHECKOUT.INSTANCE;
				break;
			case EventName.VIEWED_PRODUCT:
				name = com.klaviyo.analytics.model.EventMetric.VIEWED_PRODUCT.INSTANCE;
				break;
			default:
				name = new com.klaviyo.analytics.model.EventMetric.CUSTOM(event.name);
				break;
		}

		const nativeEvent = new com.klaviyo.analytics.model.Event(name);
		const props = event.properties ?? properties;
		if (props && typeof props === 'object') {
			const keys = Object.keys(props);
			for (let i = 0; i < keys.length; i++) {
				const propValue = props[keys[i]];
				if (propValue !== undefined && propValue !== null) {
					nativeEvent.setProperty(keys[i], toSerializable(propValue));
				}
			}
		}

		const eventValue = typeof event.value === 'number' ? event.value : value;
		if (typeof eventValue === 'number') {
			nativeEvent.setValue(java.lang.Double.valueOf(eventValue));
		}
		com.klaviyo.analytics.Klaviyo.INSTANCE.createEvent(nativeEvent);
	}
}

const PROFILE_PROPERTY_KEYS = new Set<string>([
	ProfileAttributeKey.ADDRESS1,
	ProfileAttributeKey.ADDRESS2,
	ProfileAttributeKey.CITY,
	ProfileAttributeKey.COUNTRY,
	ProfileAttributeKey.FIRST_NAME,
	ProfileAttributeKey.IMAGE,
	ProfileAttributeKey.LAST_NAME,
	ProfileAttributeKey.LATITUDE,
	ProfileAttributeKey.LONGITUDE,
	ProfileAttributeKey.ORGANIZATION,
	ProfileAttributeKey.REGION,
	ProfileAttributeKey.TIMEZONE,
	ProfileAttributeKey.TITLE,
	ProfileAttributeKey.ZIP,
]);

function toSerializable(value: any): java.io.Serializable {
	if (typeof value === 'number') {
		return java.lang.Double.valueOf(value);
	}
	if (typeof value === 'boolean') {
		return java.lang.Boolean.valueOf(value);
	}
	return Utils.dataSerialize(value, true);
}

function setProfileProperty(profile: com.klaviyo.analytics.model.Profile, key: ProfileAttributeKey, value: string | number) {
	if (value === undefined || value === null) {
		return;
	}
	profile.setProperty(toProfileKey(key), toSerializable(value));
}

function toProfileKey(key: ProfileAttributeKey, customKey?: string): com.klaviyo.analytics.model.ProfileKey {
	const keys = com.klaviyo.analytics.model.ProfileKey;
	switch (key) {
		case ProfileAttributeKey.ADDRESS1:
			return keys.ADDRESS1.INSTANCE;
		case ProfileAttributeKey.ADDRESS2:
			return keys.ADDRESS2.INSTANCE;
		case ProfileAttributeKey.ANONYMOUS_ID:
			return keys.ANONYMOUS_ID.INSTANCE;
		case ProfileAttributeKey.CITY:
			return keys.CITY.INSTANCE;
		case ProfileAttributeKey.COUNTRY:
			return keys.COUNTRY.INSTANCE;
		case ProfileAttributeKey.CUSTOM:
			return customKey ? new keys.CUSTOM(customKey) : null;
		case ProfileAttributeKey.EMAIL:
			return keys.EMAIL.INSTANCE;
		case ProfileAttributeKey.EXTERNAL_ID:
			return keys.EXTERNAL_ID.INSTANCE;
		case ProfileAttributeKey.FIRST_NAME:
			return keys.FIRST_NAME.INSTANCE;
		case ProfileAttributeKey.IMAGE:
			return keys.IMAGE.INSTANCE;
		case ProfileAttributeKey.LAST_NAME:
			return keys.LAST_NAME.INSTANCE;
		case ProfileAttributeKey.LATITUDE:
			return keys.LATITUDE.INSTANCE;
		case ProfileAttributeKey.LONGITUDE:
			return keys.LONGITUDE.INSTANCE;
		case ProfileAttributeKey.ORGANIZATION:
			return keys.ORGANIZATION.INSTANCE;
		case ProfileAttributeKey.PHONE_NUMBER:
			return keys.PHONE_NUMBER.INSTANCE;
		case ProfileAttributeKey.PUSH_STATE:
			return keys.PUSH_STATE.INSTANCE;
		case ProfileAttributeKey.PUSH_TOKEN:
			return keys.PUSH_TOKEN.INSTANCE;
		case ProfileAttributeKey.REGION:
			return keys.REGION.INSTANCE;
		case ProfileAttributeKey.TIMEZONE:
			return keys.TIMEZONE.INSTANCE;
		case ProfileAttributeKey.TITLE:
			return keys.TITLE.INSTANCE;
		case ProfileAttributeKey.ZIP:
			return keys.ZIP.INSTANCE;
	}
	return null;
}
