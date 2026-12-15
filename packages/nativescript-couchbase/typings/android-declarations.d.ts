declare namespace androidNative {	export class Array<T> {	constructor(); length: number; [index: number]: T; } }

import globalAndroid = android;


declare namespace io.github.triniwiz.plugins.couchbase {
	export class NSCCouchbase {
		static toJSONString(value: any): string;
		static resultsToJSON(results: com.couchbase.lite.ResultSet): string;
	}
}
