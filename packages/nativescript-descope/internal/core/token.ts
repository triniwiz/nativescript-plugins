/** True when the token has no readable expiry, is expired, or expires within `msThreshold`. */
export const tokenExpirationWithinThreshold = (token: string, msThreshold: number) => {
	const expiration = getTokenExpiration(token);
	return expiration ? millisecondsUntilDate(expiration) <= msThreshold : true;
};

const getTokenExpiration = (token: string) => {
	const parts = token?.split('.');
	try {
		if (parts?.length === 3 && parts[1]) {
			const claims = JSON.parse(atob(base64UrlToBase64(parts[1])));
			if (claims.exp) {
				return new Date(claims.exp * 1000);
			}
		}
	} catch (e) {}
	return undefined;
};

const base64UrlToBase64 = (value: string) => {
	const base64 = value.split('-').join('+').split('_').join('/');
	const padding = base64.length % 4;
	return padding ? base64 + '===='.slice(padding) : base64;
};

const millisecondsUntilDate = (date?: Date) => (date ? date.getTime() - new Date().getTime() : 0);
