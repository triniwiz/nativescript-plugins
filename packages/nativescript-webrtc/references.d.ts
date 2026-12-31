/// <reference path="../../references.d.ts" />

declare module 'ns:arkts' {
	export const host: any;
	export function load(name: string): any;
	export function withHandle<T>(value: any, use: (env: any, value: any) => T): T;
}
