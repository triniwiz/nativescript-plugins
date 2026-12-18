/**
 * Whether a value can be handed to Couchbase Lite as a JSON string instead of
 * being converted one property at a time: 0 unsafe, 1 safe, 2 safe but
 * undefined values must be written as null rather than dropped.
 */
export type JSONSafety = 0 | 1 | 2;
export const JSON_UNSAFE = 0;
const JSON_SAFE = 1;
const JSON_SAFE_WITH_UNDEFINED = 2;

// The range JavaScript's toISOString shares with the ISO-8601 format Couchbase Lite writes.
const MIN_ISO_TIME = -62167219200000;
const MAX_ISO_TIME = 253402300799999;

const INT64_MIN = -9223372036854775808;
const INT64_LIMIT = 9223372036854775808;

const objectPrototype = Object.prototype;

/**
 * Whether JSON.stringify produces exactly what the property-by-property
 * conversion would store: plain objects, arrays, strings, finite numbers,
 * booleans, null and dates. Blobs, wrappers, native objects, bigints,
 * class instances and sparse arrays are unsafe.
 */
let nodeCount = 0;

export function jsonSafety(value: unknown): JSONSafety {
	nodeCount = 0;
	return walk(value);
}

/** How many values the last jsonSafety call visited before it returned. */
export function lastJSONNodeCount(): number {
	return nodeCount;
}

function walk(value: unknown): JSONSafety {
	nodeCount++;
	switch (typeof value) {
		case 'string':
		case 'boolean':
			return JSON_SAFE;
		case 'number':
			return value - value === 0 ? JSON_SAFE : JSON_UNSAFE;
		case 'undefined':
			return JSON_SAFE_WITH_UNDEFINED;
		case 'object': {
			if (value === null) {
				return JSON_SAFE;
			}
			let result: JSONSafety = JSON_SAFE;
			if (Array.isArray(value)) {
				for (let i = 0, length = value.length; i < length; i++) {
					const item = value[i];
					if (item === undefined && !(i in value)) {
						return JSON_UNSAFE;
					}
					const safety = walk(item);
					if (safety === JSON_UNSAFE) {
						return JSON_UNSAFE;
					}
					if (safety > result) {
						result = safety;
					}
				}
				return result;
			}
			if (value instanceof Date) {
				const time = value.getTime();
				return time >= MIN_ISO_TIME && time <= MAX_ISO_TIME ? JSON_SAFE : JSON_UNSAFE;
			}
			const prototype = Object.getPrototypeOf(value);
			if (prototype !== objectPrototype && prototype !== null) {
				return JSON_UNSAFE;
			}
			for (const key in value) {
				const safety = walk(value[key]);
				if (safety === JSON_UNSAFE) {
					return JSON_UNSAFE;
				}
				if (safety > result) {
					result = safety;
				}
			}
			return result;
		}
		default:
			return JSON_UNSAFE;
	}
}

function undefinedToNull(key: string, value: unknown) {
	return value === undefined ? null : value;
}

export function stringify(value: unknown, safety: JSONSafety): string {
	return safety === JSON_SAFE_WITH_UNDEFINED ? JSON.stringify(value, undefinedToNull) : JSON.stringify(value);
}

/** Integers that fit a signed 64-bit value are stored as integers, everything else as doubles. */
export function isInt64(value: number): boolean {
	return value % 1 === 0 && value >= INT64_MIN && value < INT64_LIMIT;
}
