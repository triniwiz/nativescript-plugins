import { Native } from '../../native-module';
import type { NSCBlob, NSCBlobReader, NSCCollection, NSCDatabase, NSCListenerToken, NSCQuery, NSCReplicator, NativeReplicatedDocuments, NativeReplicatorStatus } from '../../native-module';
import { ConcurrencyMode, getExtension, QueryLogicalOperator, QueryMeta, ReplicatorConfiguration } from '../../common';
import type { ObjectType, QueryComparisonOperator, QueryOrderItem, QueryWhereItem, ValueType } from '../../index';
import { appPath, documentsPath, joinPath } from './paths';

const isArray = globalThis.Array.isArray;
const JSArray = globalThis.Array;
const hasOwn = Object.prototype.hasOwnProperty;

const CONFLICT_CODE = 'CouchbaseLite.8';

/** Set while a collection serializes a document, so blobs store themselves in its database. */
let saveTarget: Collection | null = null;

function prop(data: any, key: string): any {
	const value = data[key];
	if (typeof value === 'function' || (key === '__proto__' && !hasOwn.call(data, key))) {
		return undefined;
	}
	return value;
}

function defineKey(target: any, key: string, value: any) {
	if (key === '__proto__') {
		Object.defineProperty(target, key, { value, enumerable: true, writable: true, configurable: true });
	} else {
		target[key] = value;
	}
}

function toBool(value: any): boolean {
	if (value === null || value === undefined || value === false) {
		return false;
	}
	return typeof value === 'number' ? value !== 0 : true;
}

function toInt(value: any): number {
	if (typeof value === 'number') {
		return value === value ? Math.trunc(value) : 0;
	}
	return value === true ? 1 : 0;
}

function toDouble(value: any): number {
	if (typeof value === 'number') {
		return value;
	}
	return value === true ? 1 : 0;
}

function toNumber(value: any): number | null {
	if (typeof value === 'number') {
		return value;
	}
	return typeof value === 'boolean' ? (value ? 1 : 0) : null;
}

function toStr(value: any): string | null {
	return typeof value === 'string' ? value : null;
}

function toDate(value: any): Date | null {
	if (typeof value !== 'string') {
		return null;
	}
	const time = Date.parse(value);
	return time === time ? new Date(time) : null;
}

function isBlobData(value: any): boolean {
	return value['@type'] === 'blob';
}

function isDictData(value: any): boolean {
	return value !== null && typeof value === 'object' && !isArray(value) && !(value instanceof Blob) && !isBlobData(value);
}

function wrapValue(value: any, mutable: boolean, source: Collection | null): any {
	if (value === undefined || value === null) {
		return null;
	}
	if (typeof value !== 'object' || value instanceof Blob) {
		return value;
	}
	if (isArray(value)) {
		return mutable ? MutableArray._wrap(value, source) : Array._wrap(value, source);
	}
	if (isBlobData(value)) {
		return Blob._stored(value, source);
	}
	return mutable ? MutableDictionary._wrap(value, source) : Dictionary._wrap(value, source);
}

function wrapDictionary(value: any, mutable: boolean, source: Collection | null): Dictionary | null {
	if (!isDictData(value)) {
		return null;
	}
	return mutable ? MutableDictionary._wrap(value, source) : Dictionary._wrap(value, source);
}

function wrapArray(value: any, mutable: boolean, source: Collection | null): Array | null {
	if (!isArray(value)) {
		return null;
	}
	return mutable ? MutableArray._wrap(value, source) : Array._wrap(value, source);
}

function wrapBlob(value: any, source: Collection | null): Blob | null {
	if (value === null || typeof value !== 'object') {
		return null;
	}
	if (value instanceof Blob) {
		return value;
	}
	return isBlobData(value) ? Blob._stored(value, source) : null;
}

/** Deep copy of document data; blobs are shared. */
function copyData(value: any): any {
	if (value === null || typeof value !== 'object' || value instanceof Blob) {
		return value;
	}
	if (isArray(value)) {
		const length = value.length;
		const out = new JSArray(length);
		for (let i = 0; i < length; i++) {
			out[i] = copyData(value[i]);
		}
		return out;
	}
	const out = {};
	for (const key in value) {
		defineKey(out, key, copyData(value[key]));
	}
	return out;
}

function toPlain(value: any): any {
	return JSON.parse(JSON.stringify(value));
}

/** A value as stored: dates become ISO-8601 strings, wrappers their data, undefined null. */
function normalize(value: any): any {
	if (value === null || value === undefined) {
		return null;
	}
	switch (typeof value) {
		case 'string':
		case 'number':
		case 'boolean':
			return value;
		case 'bigint':
			return Number(value);
		case 'object':
			return normalizeObject(value);
		default:
			return undefined;
	}
}

function normalizeObject(value: any): any {
	if (isArray(value)) {
		const length = value.length;
		const out = new JSArray(length);
		for (let i = 0; i < length; i++) {
			const item = normalize(value[i]);
			out[i] = item === undefined ? null : item;
		}
		return out;
	}
	if (value instanceof Date) {
		return value.toISOString();
	}
	if (value instanceof Blob) {
		return value;
	}
	if (value instanceof Dictionary || value instanceof Array) {
		return value._mutable ? value._data : copyData(value._data);
	}
	const out = {};
	for (const key in value) {
		const item = normalize(value[key]);
		if (item !== undefined) {
			defineKey(out, key, item);
		}
	}
	return out;
}

function toBytes(content: any): Uint8Array {
	if (content instanceof Uint8Array) {
		return content;
	}
	if (content instanceof ArrayBuffer) {
		return new Uint8Array(content);
	}
	if (ArrayBuffer.isView(content)) {
		return new Uint8Array(content.buffer, content.byteOffset, content.byteLength);
	}
	if (isArray(content)) {
		return Uint8Array.from(content);
	}
	throw new TypeError('Blob content must be an ArrayBuffer, a typed array or an array of bytes');
}

function conflictError(): Error {
	const error = new Error('Document update conflict');
	(error as any).code = CONFLICT_CODE;
	return error;
}

function checkIndex(index: number, length: number) {
	if (!(index >= 0 && index < length)) {
		throw new RangeError(`Array index ${index} is out of range`);
	}
}

export class Dictionary {
	_data: any;
	_source: Collection | null;
	declare _mutable: boolean;

	static _wrap(data: any, source: Collection | null): Dictionary {
		const dictionary = new Dictionary();
		dictionary._data = data;
		dictionary._source = source;
		return dictionary;
	}

	static fromNative(value: any): Dictionary | null {
		return isDictData(value) ? Dictionary._wrap(value, null) : null;
	}

	get native() {
		return this._data;
	}

	getKeys(): string[] {
		return Object.keys(this._data);
	}

	getValue(key: string): any {
		return wrapValue(prop(this._data, key), this._mutable, this._source);
	}

	getNumber(key: string): number {
		return toNumber(prop(this._data, key));
	}

	toMutable(): MutableDictionary {
		return MutableDictionary._wrap(copyData(this._data), this._source);
	}

	contains(key: string): boolean {
		return hasOwn.call(this._data, key);
	}

	getBoolean(key: string): boolean {
		return toBool(prop(this._data, key));
	}

	getDictionary(key: string): Dictionary {
		return wrapDictionary(prop(this._data, key), this._mutable, this._source);
	}

	getString(key: string): string {
		return toStr(prop(this._data, key));
	}

	getFloat(key: string): number {
		return Math.fround(toDouble(prop(this._data, key)));
	}

	getBlob(key: string): Blob {
		return wrapBlob(prop(this._data, key), this._source);
	}

	isEmpty(): boolean {
		for (const _ in this._data) {
			return false;
		}
		return true;
	}

	getLong(key: string): number {
		return toInt(prop(this._data, key));
	}

	getDouble(key: string): number {
		return toDouble(prop(this._data, key));
	}

	getDate(key: string): Date {
		return toDate(prop(this._data, key));
	}

	get count(): number {
		return Object.keys(this._data).length;
	}

	toJSON(): any {
		return toPlain(this._data);
	}

	getInt(key: string): number {
		return toInt(prop(this._data, key));
	}

	getArray(key: string): Array {
		return wrapArray(prop(this._data, key), this._mutable, this._source);
	}
}
Dictionary.prototype._mutable = false;

export class MutableDictionary extends Dictionary {
	constructor(value?: ObjectType) {
		super();
		this._data = value != null && typeof value === 'object' && !isArray(value) ? normalizeObject(value) : {};
		this._source = null;
	}

	static _wrap(data: any, source: Collection | null): MutableDictionary {
		const dictionary = Object.create(MutableDictionary.prototype) as MutableDictionary;
		dictionary._data = data;
		dictionary._source = source;
		return dictionary;
	}

	static fromNative(value: any): MutableDictionary | null {
		return isDictData(value) ? MutableDictionary._wrap(value, null) : null;
	}

	get native() {
		return this._data;
	}

	setDate(key: string, value: Date): this {
		defineKey(this._data, key, value ? value.toISOString() : null);
		return this;
	}

	setBoolean(key: string, value: boolean): this {
		defineKey(this._data, key, !!value);
		return this;
	}

	setBlob(key: string, blob: Blob): this {
		defineKey(this._data, key, blob ?? null);
		return this;
	}

	remove(key: string): this {
		delete this._data[key];
		return this;
	}

	setDictionary(key: string, value: Dictionary): this {
		defineKey(this._data, key, value ? normalizeObject(value) : null);
		return this;
	}

	setInt(key: string, value: number): this {
		defineKey(this._data, key, toInt(value));
		return this;
	}

	setLong(key: string, value: number): this {
		defineKey(this._data, key, toInt(value));
		return this;
	}

	setData(value: Map<string, ValueType>): this {
		if (value instanceof Map) {
			value.forEach((item, key) => {
				this.setValue(key, item);
			});
		}
		return this;
	}

	setArray(key: string, value: Array): this {
		defineKey(this._data, key, value ? normalizeObject(value) : null);
		return this;
	}

	setFloat(key: string, value: number): this {
		defineKey(this._data, key, Math.fround(toDouble(value)));
		return this;
	}

	toJSON() {
		return toPlain(this._data);
	}

	setJSON(value: { [key: string]: ValueType }): this {
		if (value != null && typeof value === 'object') {
			for (const key of Object.keys(value)) {
				this.setValue(key, value[key]);
			}
		}
		return this;
	}

	setValue(key: string, value: ValueType): this {
		const item = normalize(value);
		if (item !== undefined) {
			defineKey(this._data, key, item);
		}
		return this;
	}

	setString(key: string, value: string): this {
		defineKey(this._data, key, value ?? null);
		return this;
	}

	setDouble(key: string, value: number): this {
		defineKey(this._data, key, toDouble(value));
		return this;
	}
}
MutableDictionary.prototype._mutable = true;

export class Array {
	_data: any[];
	_source: Collection | null;
	declare _mutable: boolean;

	static _wrap(data: any[], source: Collection | null): Array {
		const array = new Array();
		array._data = data;
		array._source = source;
		return array;
	}

	static fromNative(value: any): Array | null {
		return isArray(value) ? Array._wrap(value, null) : null;
	}

	get native() {
		return this._data;
	}

	getDouble(index: number): number {
		return toDouble(this._data[index]);
	}

	getString(index: number): string {
		return toStr(this._data[index]);
	}

	getDictionary(index: number): Dictionary {
		return wrapDictionary(this._data[index], this._mutable, this._source);
	}

	toMutable(): MutableArray {
		return MutableArray._wrap(copyData(this._data), this._source);
	}

	getLong(index: number): number {
		return toInt(this._data[index]);
	}

	getInt(index: number): number {
		return toInt(this._data[index]);
	}

	getDate(index: number): Date {
		return toDate(this._data[index]);
	}

	getBoolean(index: number): boolean {
		return toBool(this._data[index]);
	}

	getBlob(index: number): Blob {
		return wrapBlob(this._data[index], this._source);
	}

	getValue(index: number): any {
		return wrapValue(this._data[index], this._mutable, this._source);
	}

	get count(): number {
		return this._data.length;
	}

	toJSON() {
		return toPlain(this._data);
	}

	getArray(index: number): Array {
		return wrapArray(this._data[index], this._mutable, this._source);
	}

	getFloat(index: number): number {
		return Math.fround(toDouble(this._data[index]));
	}
}
Array.prototype._mutable = false;

export class MutableArray extends Array {
	constructor(value?: ValueType[]) {
		super();
		this._data = isArray(value) ? normalizeObject(value) : [];
		this._source = null;
	}

	static _wrap(data: any[], source: Collection | null): MutableArray {
		const array = Object.create(MutableArray.prototype) as MutableArray;
		array._data = data;
		array._source = source;
		return array;
	}

	static fromNative(value: any): MutableArray | null {
		return isArray(value) ? MutableArray._wrap(value, null) : null;
	}

	get native() {
		return this._data;
	}

	private _set(index: number, value: any): this {
		checkIndex(index, this._data.length);
		this._data[index] = value;
		return this;
	}

	private _insert(index: number, value: any): this {
		checkIndex(index, this._data.length + 1);
		this._data.splice(index, 0, value);
		return this;
	}

	addDictionary(value: Dictionary): this {
		this._data.push(value ? normalizeObject(value) : null);
		return this;
	}

	insertDictionary(index: number, value: Dictionary): this {
		return this._insert(index, value ? normalizeObject(value) : null);
	}

	setDictionary(index: number, value: Dictionary): this {
		return this._set(index, value ? normalizeObject(value) : null);
	}

	addArray(value: Array): this {
		this._data.push(value ? normalizeObject(value) : null);
		return this;
	}

	insertArray(index: number, value: Array): this {
		return this._insert(index, value ? normalizeObject(value) : null);
	}

	setArray(index: number, value: Array): this {
		return this._set(index, value ? normalizeObject(value) : null);
	}

	addDate(value: Date): this {
		this._data.push(value ? value.toISOString() : null);
		return this;
	}

	insertDate(index: number, value: Date): this {
		return this._insert(index, value ? value.toISOString() : null);
	}

	setDate(index: number, value: Date): this {
		return this._set(index, value ? value.toISOString() : null);
	}

	addDouble(value: number): this {
		this._data.push(toDouble(value));
		return this;
	}

	insertDouble(index: number, value: number): this {
		return this._insert(index, toDouble(value));
	}

	setDouble(index: number, value: number): this {
		return this._set(index, toDouble(value));
	}

	remove(index: number): this {
		checkIndex(index, this._data.length);
		this._data.splice(index, 1);
		return this;
	}

	addFloat(value: number): this {
		this._data.push(Math.fround(toDouble(value)));
		return this;
	}

	insertFloat(index: number, value: number): this {
		return this._insert(index, Math.fround(toDouble(value)));
	}

	setFloat(index: number, value: number): this {
		return this._set(index, Math.fround(toDouble(value)));
	}

	addInt(value: number): this {
		this._data.push(toInt(value));
		return this;
	}

	insertInt(index: number, value: number): this {
		return this._insert(index, toInt(value));
	}

	setInt(index: number, value: number): this {
		return this._set(index, toInt(value));
	}

	addBoolean(value: boolean): this {
		this._data.push(!!value);
		return this;
	}

	insertBoolean(index: number, value: boolean): this {
		return this._insert(index, !!value);
	}

	setBoolean(index: number, value: boolean): this {
		return this._set(index, !!value);
	}

	addLong(value: number): this {
		this._data.push(toInt(value));
		return this;
	}

	insertLong(index: number, value: number): this {
		return this._insert(index, toInt(value));
	}

	setLong(index: number, value: number): this {
		return this._set(index, toInt(value));
	}

	toJSON() {
		return toPlain(this._data);
	}

	addString(value: string): this {
		this._data.push(value ?? null);
		return this;
	}

	insertString(index: number, value: string): this {
		return this._insert(index, value ?? null);
	}

	setString(index: number, value: string): this {
		return this._set(index, value ?? null);
	}

	insertValue(index: number, value: ValueType): this {
		const item = normalize(value);
		return item === undefined ? this : this._insert(index, item);
	}

	setValue(index: number, value: ValueType): this {
		const item = normalize(value);
		return item === undefined ? this : this._set(index, item);
	}

	addValue(value: ValueType): this {
		const item = normalize(value);
		if (item !== undefined) {
			this._data.push(item);
		}
		return this;
	}

	setData(value: ValueType[]): this {
		const data = isArray(value) ? normalizeObject(value) : [];
		this._data.length = 0;
		for (let i = 0; i < data.length; i++) {
			this._data.push(data[i]);
		}
		return this;
	}

	addBlob(value: Blob): this {
		this._data.push(value ?? null);
		return this;
	}

	setBlob(index: number, value: Blob): this {
		return this._set(index, value ?? null);
	}

	insertBlob(index: number, value: Blob): this {
		return this._insert(index, value ?? null);
	}
}
MutableArray.prototype._mutable = true;

export class Document {
	_id: string;
	_rev: string | null;
	/** The properties JSON as read; null once the data diverges from it. */
	_text: string | null;
	_data: any;
	_collection: Collection | null;
	_json: any;
	declare _mutable: boolean;

	static _fromNative(collection: Collection, id: string, raw: string): Document {
		const doc = new Document();
		const newline = raw.indexOf('\n');
		doc._id = id;
		doc._rev = raw.substring(0, newline);
		doc._text = raw.substring(newline + 1);
		doc._collection = collection;
		return doc;
	}

	static fromNative(document: any): Document | null {
		return document instanceof Document ? document : null;
	}

	get _props(): any {
		let data = this._data;
		if (data === undefined) {
			data = this._data = JSON.parse(this._text);
		}
		return data;
	}

	get native() {
		return this._props;
	}

	get id(): string {
		return this._id;
	}

	getKeys(): string[] {
		return Object.keys(this._props);
	}

	toMutable(): MutableDocument {
		const data = this._text !== null && this._text !== undefined ? JSON.parse(this._text) : copyData(this._props);
		return MutableDocument._create(this.id, this._rev, this._collection, data);
	}

	getString(key: string): string {
		return toStr(prop(this._props, key));
	}

	getFloat(key: string): number {
		return Math.fround(toDouble(prop(this._props, key)));
	}

	getDouble(key: string): number {
		return toDouble(prop(this._props, key));
	}

	getBoolean(key: string): boolean {
		return toBool(prop(this._props, key));
	}

	getLong(key: string): number {
		return toInt(prop(this._props, key));
	}

	getArray(key: string): Array {
		return wrapArray(prop(this._props, key), this._mutable, this._collection);
	}

	getDictionary(key: string): Dictionary {
		return wrapDictionary(prop(this._props, key), this._mutable, this._collection);
	}

	getValue(key: string): ValueType {
		return wrapValue(prop(this._props, key), this._mutable, this._collection);
	}

	getBlob(key: string): Blob {
		return wrapBlob(prop(this._props, key), this._collection);
	}

	toJSON() {
		let json = this._json;
		if (json === undefined) {
			json = this._json = this._text !== null && this._text !== undefined ? JSON.parse(this._text) : toPlain(this._props);
		}
		return json;
	}
}
Document.prototype._mutable = false;

export class MutableDocument extends Document {
	/** A document id, an object to seed the document with, or both. */
	constructor(id?: string | ObjectType, data?: ObjectType) {
		super();
		const documentId = typeof id === 'string' ? id : null;
		const content = documentId === null && id != null && typeof id === 'object' ? id : data;
		this._id = documentId;
		this._rev = null;
		this._text = null;
		this._collection = null;
		this._data = content != null && typeof content === 'object' && !isArray(content) ? normalizeObject(content) : {};
	}

	static _create(id: string, rev: string | null, collection: Collection | null, data: any): MutableDocument {
		const doc = Object.create(MutableDocument.prototype) as MutableDocument;
		doc._id = id;
		doc._rev = rev;
		doc._text = null;
		doc._collection = collection;
		doc._data = data;
		return doc;
	}

	static fromNative(document: any): MutableDocument | null {
		return document instanceof MutableDocument ? document : null;
	}

	get native() {
		return this._data;
	}

	get id(): string {
		let id = this._id;
		if (id === null || id === undefined) {
			id = this._id = Native.newDocumentId();
		}
		return id;
	}

	toMutable(): MutableDocument {
		return MutableDocument._create(this.id, this._rev, this._collection, copyData(this._data));
	}

	setString(key: string, value: string): this {
		defineKey(this._data, key, value ?? null);
		return this;
	}

	setFloat(key: string, value: number): this {
		defineKey(this._data, key, Math.fround(toDouble(value)));
		return this;
	}

	setDouble(key: string, value: number): this {
		defineKey(this._data, key, toDouble(value));
		return this;
	}

	setDate(key: string, value: Date): this {
		defineKey(this._data, key, value ? value.toISOString() : null);
		return this;
	}

	setBoolean(key: string, value: boolean): this {
		defineKey(this._data, key, !!value);
		return this;
	}

	setLong(key: string, value: number): this {
		defineKey(this._data, key, toInt(value));
		return this;
	}

	setArray(key: string, value: Array): this {
		defineKey(this._data, key, value ? normalizeObject(value) : null);
		return this;
	}

	setDictionary(key: string, value: Dictionary): this {
		defineKey(this._data, key, value ? normalizeObject(value) : null);
		return this;
	}

	setValue(key: string, value: ValueType): this {
		const item = normalize(value);
		if (item !== undefined) {
			defineKey(this._data, key, item);
		}
		return this;
	}

	setBlob(key: string, value: Blob): this {
		defineKey(this._data, key, value ?? null);
		return this;
	}

	toJSON() {
		return toPlain(this._data);
	}
}
MutableDocument.prototype._mutable = true;

export class Scope {
	_db: CouchBase;
	_name: string;
	_native: { database: NSCDatabase; name: string };

	static _create(db: CouchBase, name: string): Scope {
		const scope = new Scope();
		scope._db = db;
		scope._name = name;
		return scope;
	}

	get native() {
		return this._native ?? (this._native = { database: this._db.native, name: this._name });
	}

	get name(): string {
		return this._name;
	}

	get collections(): Collection[] {
		const names = this._db.native.collectionNames(this._name);
		const ret = new JSArray(names.length);
		for (let i = 0; i < names.length; i++) {
			ret[i] = this._db.getCollection(names[i], this._name);
		}
		return ret;
	}

	getCollection(name: string): Collection | null {
		return this._db.getCollection(name, this._name);
	}
}

export class Listener {
	_native: NSCListenerToken;

	static _create(token: NSCListenerToken): Listener {
		const listener = new Listener();
		listener._native = token;
		return listener;
	}

	get native() {
		return this._native;
	}

	remove() {
		this._native?.remove();
	}
}

export class Index {}

export class ValueIndexConfiguration extends Index {
	private _native: { expressions: string[] };

	constructor(expressions: string[]) {
		super();
		this._native = { expressions: expressions.slice() };
	}

	get native() {
		return this._native;
	}
}

export class FullTextIndexConfiguration extends Index {
	private _native: { expressions: string[]; language: string | null; ignoreAccents: boolean };

	constructor(expressions: string[]) {
		super();
		this._native = { expressions: expressions.slice(), language: null, ignoreAccents: false };
	}

	get native() {
		return this._native;
	}

	setLanguage(language: string): this {
		this._native.language = language ?? null;
		return this;
	}

	getLanguage(): string {
		return this._native.language;
	}

	isIgnoringAccents(): boolean {
		return this._native.ignoreAccents;
	}

	ignoreAccents(ignoreAccents: boolean): this {
		this._native.ignoreAccents = !!ignoreAccents;
		return this;
	}
}

export class Collection {
	_native: NSCCollection;
	_db: CouchBase;
	private _name: string;
	private _scope: Scope;

	static _create(db: CouchBase, native: NSCCollection): Collection {
		const collection = new Collection();
		collection._db = db;
		collection._native = native;
		return collection;
	}

	static fromNative(value: any): Collection | null {
		return value instanceof Collection ? value : null;
	}

	get native() {
		return this._native;
	}

	addChangeListener(callback: (collection: Collection, documentIDs: string[]) => void): Listener {
		return Listener._create(this._native.addChangeListener((ids) => callback(this, ids)));
	}

	addDocumentChangeListener(id: string, callback: (id: string, collection: Collection) => void): Listener {
		return Listener._create(this._native.addDocumentChangeListener(id, (documentID) => callback(documentID, this)));
	}

	createIndex(name: string, index: Index): void {
		if (index instanceof ValueIndexConfiguration) {
			this._native.createValueIndex(name, index.native.expressions.join(', '));
		} else if (index instanceof FullTextIndexConfiguration) {
			const config = index.native;
			this._native.createFullTextIndex(name, config.expressions.join(', '), config.ignoreAccents, config.language);
		}
	}

	save(document: MutableDocument, concurrencyMode: ConcurrencyMode = ConcurrencyMode.LastWriteWins) {
		if (!(document instanceof MutableDocument)) {
			throw new TypeError('Only a MutableDocument can be saved');
		}
		let json: string;
		const previous = saveTarget;
		saveTarget = this;
		try {
			json = JSON.stringify(document._data);
		} finally {
			saveTarget = previous;
		}
		const rev = this._native.save(document.id, json, concurrencyMode === ConcurrencyMode.FailOnConflict ? 1 : 0, document._rev ?? null);
		if (rev === null) {
			throw conflictError();
		}
		document._rev = rev;
		document._collection = this;
	}

	delete(document: Document, concurrencyMode: ConcurrencyMode = ConcurrencyMode.LastWriteWins): boolean {
		return this._native.delete(document.id, concurrencyMode === ConcurrencyMode.FailOnConflict ? 1 : 0, document._rev ?? null);
	}

	purge(documentOrId: string | Document) {
		if (typeof documentOrId === 'string') {
			this._native.purge(documentOrId);
		} else if (documentOrId instanceof Document) {
			this._native.purge(documentOrId.id);
		}
	}

	close() {}

	get name(): string {
		return this._name ?? (this._name = this._native.name);
	}

	get count(): number {
		return this._native.count;
	}

	getDocument(documentId: string): Document | null {
		const raw = this._native.getDocument(documentId);
		return raw === null ? null : Document._fromNative(this, documentId, raw);
	}

	get scope(): Scope {
		return this._scope ?? (this._scope = Scope._create(this._db, this._native.scopeName));
	}

	getDocumentExpiration(id: string): Date | null {
		const time = this._native.getDocumentExpiration(id);
		return time === null ? null : new Date(time);
	}

	get indexes(): Set<string> {
		return new Set(this._native.indexNames());
	}

	setDocumentExpiration(id: string, date: Date) {
		this._native.setDocumentExpiration(id, date ? date.getTime() : null);
	}

	deleteIndex(name: string) {
		this._native.deleteIndex(name);
	}
}

export class CouchBase {
	private _native: NSCDatabase;
	private _defaultCollection: Collection = null;
	private _defaultScope: Scope = null;

	constructor(name: string) {
		this._native = new Native.NSCDatabase(name, documentsPath());
	}

	get native() {
		return this._native;
	}

	close() {
		this._native.close();
	}

	inBatch(batch: () => void) {
		this._native.beginTransaction();
		let commit = false;
		try {
			batch();
			commit = true;
		} finally {
			this._native.endTransaction(commit);
		}
	}

	createQuery(query: string): Query {
		return Query._create(this, this._native.createQuery(query));
	}

	get defaultCollection(): Collection {
		return this._defaultCollection ?? (this._defaultCollection = Collection._create(this, this._native.defaultCollection()));
	}

	get defaultScope(): Scope {
		return this._defaultScope ?? (this._defaultScope = Scope._create(this, '_default'));
	}

	createCollection(name: string, scope?: string): Collection {
		return Collection._create(this, this._native.createCollection(name, scope ?? null));
	}

	getCollection(name: string, scope?: string): Collection | null {
		const native = this._native.getCollection(name, scope ?? null);
		return native === null ? null : Collection._create(this, native);
	}

	deleteCollection(name: string, scope?: string): void {
		this._native.deleteCollection(name, scope ?? null);
	}

	destroyDatabase() {
		this._native.delete();
	}
}

function quoteIdentifier(name: string): string {
	return '`' + name.split('`').join('``') + '`';
}

function propertyPath(property: string): string {
	const parts = property.split('.');
	for (let i = 0; i < parts.length; i++) {
		parts[i] = quoteIdentifier(parts[i]);
	}
	return parts.join('.');
}

function isCollationWord(word: string): boolean {
	if (!word) {
		return false;
	}
	for (let i = 0; i < word.length; i++) {
		const c = word.charCodeAt(i);
		if (!((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 95)) {
			return false;
		}
	}
	return true;
}

/** QueryBuilder state as SQL++, with every value bound as a parameter. */
class SQLWriter {
	params: { [name: string]: any } = {};
	private count = 0;

	value(value: any): string {
		const name = 'p' + this.count++;
		this.params[name] = value instanceof Date ? value.toISOString() : normalize(value);
		return '$' + name;
	}

	comparison(item: QueryWhereItem): string {
		const property = propertyPath(item.property);
		const value = item.value;
		switch (item.comparison as QueryComparisonOperator) {
			case 'equalTo':
				return `${property} = ${this.value(value)}`;
			case 'notEqualTo':
				return `${property} != ${this.value(value)}`;
			case 'greaterThan':
				return `${property} > ${this.value(value)}`;
			case 'greaterThanOrEqualTo':
				return `${property} >= ${this.value(value)}`;
			case 'lessThan':
				return `${property} < ${this.value(value)}`;
			case 'lessThanOrEqualTo':
				return `${property} <= ${this.value(value)}`;
			case 'add':
				return `${property} + ${this.value(value)}`;
			case 'subtract':
				return `${property} - ${this.value(value)}`;
			case 'multiply':
				return `${property} * ${this.value(value)}`;
			case 'divide':
				return `${property} / ${this.value(value)}`;
			case 'modulo':
				return `${property} % ${this.value(value)}`;
			case 'between':
				if (!isArray(value) || value.length !== 2) {
					throw new Error(`between: ${item.property} needs a [min, max] value`);
				}
				return `${property} BETWEEN ${this.value(value[0])} AND ${this.value(value[1])}`;
			case 'contains':
				return `ARRAY_CONTAINS(${property}, ${this.value(value)})`;
			case 'in': {
				const values = isArray(value) ? value : [value];
				return `${property} IN [${values.map((v) => this.value(v)).join(', ')}]`;
			}
			case 'is':
				return `${property} IS ${this.value(value)}`;
			case 'isNot':
				return `${property} IS NOT ${this.value(value)}`;
			case 'isNullOrMissing':
			case 'isNotValued':
				return `${property} IS NOT VALUED`;
			case 'notNullOrMissing':
			case 'isValued':
				return `${property} IS VALUED`;
			case 'like':
				return `LOWER(${property}) LIKE ${this.value(value)}`;
			case 'regex':
				return `REGEXP_LIKE(${property}, ${this.value(value)})`;
			case 'collate': {
				const words = String(value ?? '').trim().split(' ').filter((w) => w.length > 0);
				if (!words.length || !words.every(isCollationWord)) {
					throw new Error(`collate: invalid collation ${value}`);
				}
				return `${property} COLLATE (${words.join(' ')})`;
			}
			default:
				throw new Error(`Unsupported comparison: ${item.comparison}`);
		}
	}
}

export class QueryBuilder {
	private select: string[] = [QueryMeta.ALL, QueryMeta.ID];
	private from: Collection;
	private where: QueryWhereItem[];
	private groupBy: string[];
	private order: QueryOrderItem[];
	private limit: number;
	private offset: number;

	setSelect(select: string[] = [QueryMeta.ALL, QueryMeta.ID]): this {
		this.select = select;
		return this;
	}

	setFrom(collection: Collection): this {
		this.from = collection;
		return this;
	}

	setWhere(where: QueryWhereItem[]): this {
		this.where = where;
		return this;
	}

	setGroupBy(groupBy: string[]): this {
		this.groupBy = groupBy;
		return this;
	}

	setOrder(order: QueryOrderItem[]): this {
		this.order = order;
		return this;
	}

	setLimit(limit: number): this {
		this.limit = limit;
		return this;
	}

	setOffset(offset: number): this {
		this.offset = offset;
		return this;
	}

	_toSQL(): { sql: string; parameters: { [name: string]: any } } {
		if (!this.from) {
			throw new Error('from: Collection not set');
		}
		const writer = new SQLWriter();
		const select = this.select && this.select.length ? this.select : [QueryMeta.ALL, QueryMeta.ID];
		const columns = select.map((item) => (item === QueryMeta.ID ? 'META().id' : item === QueryMeta.ALL ? '*' : propertyPath(item)));
		let sql = `SELECT ${columns.join(', ')} FROM ${quoteIdentifier(this.from.scope.name)}.${quoteIdentifier(this.from.name)}`;

		let condition: string = null;
		if (isArray(this.where)) {
			for (const item of this.where) {
				if (item.logical === QueryLogicalOperator.AND) {
					if (!condition) break;
					condition = `(${condition}) AND (${writer.comparison(item)})`;
				} else if (item.logical === QueryLogicalOperator.OR) {
					if (!condition) break;
					condition = `(${condition}) OR (${writer.comparison(item)})`;
				} else {
					condition = writer.comparison(item);
				}
			}
		}
		if (condition) {
			sql += ` WHERE ${condition}`;
		}
		if (isArray(this.groupBy) && this.groupBy.length) {
			sql += ` GROUP BY ${this.groupBy.map(propertyPath).join(', ')}`;
		}
		if (isArray(this.order) && this.order.length) {
			sql += ` ORDER BY ${this.order.map((item) => `${propertyPath(item.property)} ${item.direction === 'desc' ? 'DESC' : 'ASC'}`).join(', ')}`;
		}
		if (typeof this.limit === 'number') {
			sql += ` LIMIT ${Math.max(0, Math.trunc(this.limit) || 0)}`;
			if (typeof this.offset === 'number') {
				sql += ` OFFSET ${Math.max(0, Math.trunc(this.offset) || 0)}`;
			}
		}
		return { sql, parameters: writer.params };
	}

	build(): Query {
		const { sql, parameters } = this._toSQL();
		const db = this.from._db;
		const native = db.native.createQuery(sql);
		for (const _ in parameters) {
			native.setParameters(JSON.stringify(parameters));
			break;
		}
		return Query._create(db, native, this.from);
	}
}

export class Result {
	_row: any;
	_columns: string[];
	_source: Collection | null;

	static _create(row: any, columns: string[], source: Collection | null): Result {
		const result = new Result();
		result._row = row;
		result._columns = columns;
		result._source = source;
		return result;
	}

	get native() {
		return this._row;
	}

	private _get(keyOrIndex: string | number): any {
		if (typeof keyOrIndex === 'number') {
			const key = this._columns[keyOrIndex];
			return key === undefined ? undefined : prop(this._row, key);
		}
		return prop(this._row, keyOrIndex);
	}

	getDouble(key: string): number;
	getDouble(index: number): number;
	getDouble(keyOrIndex: any): number {
		return toDouble(this._get(keyOrIndex));
	}

	getString(key: string): string;
	getString(index: number): string;
	getString(keyOrIndex: any): string {
		return toStr(this._get(keyOrIndex));
	}

	getDictionary(key: string): Dictionary;
	getDictionary(index: number): Dictionary;
	getDictionary(keyOrIndex: any): Dictionary {
		return wrapDictionary(this._get(keyOrIndex), false, this._source);
	}

	getLong(key: string): number;
	getLong(index: number): number;
	getLong(keyOrIndex: any): number {
		return toInt(this._get(keyOrIndex));
	}

	getBoolean(key: string): boolean;
	getBoolean(index: number): boolean;
	getBoolean(keyOrIndex: any): boolean {
		return toBool(this._get(keyOrIndex));
	}

	getFloat(key: string): number;
	getFloat(index: number): number;
	getFloat(keyOrIndex: any): number {
		return Math.fround(toDouble(this._get(keyOrIndex)));
	}

	getInt(key: string): number;
	getInt(index: number): number;
	getInt(keyOrIndex: any): number {
		return toInt(this._get(keyOrIndex));
	}

	getBlob(key: string): Blob;
	getBlob(index: number): Blob;
	getBlob(keyOrIndex: any): Blob {
		return wrapBlob(this._get(keyOrIndex), this._source);
	}

	getDate(key: string): Date;
	getDate(index: number): Date;
	getDate(keyOrIndex: any): Date {
		return toDate(this._get(keyOrIndex));
	}

	getArray(key: string): Array;
	getArray(index: number): Array;
	getArray(keyOrIndex: any): Array {
		return wrapArray(this._get(keyOrIndex), false, this._source);
	}

	getKeys(): string[] {
		const columns = this._columns;
		const ret = [];
		for (let i = 0; i < columns.length; i++) {
			if (hasOwn.call(this._row, columns[i])) {
				ret.push(columns[i]);
			}
		}
		return ret;
	}

	getValue(key: string): any;
	getValue(index: number): any;
	getValue(keyOrIndex: any): any {
		return wrapValue(this._get(keyOrIndex), false, this._source);
	}

	get count(): number {
		return this._columns.length;
	}

	toJSON() {
		return this._row;
	}
}

export class ResultSet {
	_rows: any[];
	_columns: string[];
	_source: Collection | null;
	_cursor: number;
	private _allResults: Result[];

	static _create(rows: any[], columns: string[], source: Collection | null): ResultSet {
		const set = new ResultSet();
		set._rows = rows;
		set._columns = columns;
		set._source = source;
		set._cursor = 0;
		return set;
	}

	get native() {
		return this._rows;
	}

	allResults(): Result[] {
		if (this._allResults !== undefined) {
			return this._allResults;
		}
		const rows = this._rows;
		const start = this._cursor;
		const ret = new JSArray(rows.length - start);
		for (let i = start; i < rows.length; i++) {
			ret[i - start] = Result._create(rows[i], this._columns, this._source);
		}
		this._cursor = rows.length;
		this._allResults = ret;
		return ret;
	}

	/** Every remaining result as a plain object; consumes the result set like allResults(). */
	toJSON(): any[] {
		const all = this._allResults;
		if (all !== undefined) {
			const ret = new JSArray(all.length);
			for (let i = 0; i < all.length; i++) {
				ret[i] = all[i].toJSON();
			}
			return ret;
		}
		const start = this._cursor;
		this._cursor = this._rows.length;
		return start === 0 ? this._rows : this._rows.slice(start);
	}

	[Symbol.iterator](): Iterator<Result> {
		return {
			next: () => {
				if (this._cursor < this._rows.length) {
					return { value: Result._create(this._rows[this._cursor++], this._columns, this._source), done: false };
				}
				return { value: undefined, done: true };
			},
		};
	}

	async *[Symbol.asyncIterator](): AsyncGenerator<Result> {
		while (this._cursor < this._rows.length) {
			yield Result._create(this._rows[this._cursor++], this._columns, this._source);
		}
	}
}

export class Query {
	_native: NSCQuery;
	_db: CouchBase;
	_from: Collection | null;
	private _columns: string[];

	static _create(db: CouchBase, native: NSCQuery, from: Collection | null = null): Query {
		const query = new Query();
		query._db = db;
		query._native = native;
		query._from = from;
		return query;
	}

	get native() {
		return this._native;
	}

	private get _source(): Collection {
		return this._from ?? this._db.defaultCollection;
	}

	private _columnNames(): string[] {
		return this._columns ?? (this._columns = this._native.columnNames());
	}

	private _results(json: string): ResultSet {
		return ResultSet._create(JSON.parse(json), this._columnNames(), this._source);
	}

	addChangeListener(callback: (query: Query, results: ResultSet, error: any) => void): Listener {
		return Listener._create(
			this._native.addChangeListener((results) => {
				if (typeof results === 'string') {
					callback(this, this._results(results), null);
				} else {
					callback(this, null, results);
				}
			}),
		);
	}

	execute(): ResultSet {
		return this._results(this._native.execute());
	}

	/** The query plan, for checking index use. */
	explain(): string {
		return this._native.explain();
	}
}

const ACTIVITY_BUSY = 4;

export interface ReplicatorStatus {
	/** As CBLReplicatorActivityLevel: 0 stopped, 1 offline, 2 connecting, 3 idle, 4 busy. */
	activity: number;
	progress: { complete: number; documentCount: number };
	error: Error | null;
}

function replicatorStatus(status: NativeReplicatorStatus): ReplicatorStatus {
	return { activity: status.activity, progress: { complete: status.complete, documentCount: status.documentCount }, error: status.error };
}

export class Replicator {
	private _native: NSCReplicator;

	constructor(config: ReplicatorConfiguration) {
		const type = config.direction === 'push' ? 1 : config.direction === 'pull' ? 2 : 0;
		const native = new Native.NSCReplicator(config.remoteUrl, type, !!config.continuous);
		if (isArray(config.collections)) {
			for (const collection of config.collections) {
				const channels = config.channels instanceof Map ? config.channels.get(collection) : null;
				native.addCollection(collection.native, isArray(channels) && channels.length ? channels : null, null);
			}
		}
		if (config.username && config.password) {
			native.setBasicAuth(config.username, config.password);
		}
		if (config.sessionId) {
			native.setSessionAuth(config.sessionId, config.cookieName || null);
		}
		if ('autoPurge' in config) {
			native.setAutoPurge(!!config.autoPurge);
		}
		if (config.headers instanceof Map && config.headers.size > 0) {
			const headers = {};
			for (const [key, value] of config.headers) {
				headers[key] = value;
			}
			native.setHeaders(JSON.stringify(headers));
		}
		native.create();
		this._native = native;
	}

	get native() {
		return this._native;
	}

	start() {
		this._native.start(false);
	}

	stop() {
		this._native.stop();
	}

	isRunning() {
		return this._native.status.activity === ACTIVITY_BUSY;
	}

	get status(): ReplicatorStatus {
		return replicatorStatus(this._native.status);
	}

	addChangeListener(callback: (replicator: Replicator, status: ReplicatorStatus) => void): Listener {
		return Listener._create(this._native.addChangeListener((status) => callback(this, replicatorStatus(status))));
	}

	addDocumentReplicationListener(callback: (replicator: Replicator, event: NativeReplicatedDocuments) => void): Listener {
		return Listener._create(this._native.addDocumentListener((event) => callback(this, event)));
	}
}

export class Stream {
	private _reader: NSCBlobReader | null;
	private _buffer: Uint8Array | null;
	private _offset = 0;

	static _create(reader: NSCBlobReader | null, buffer: ArrayBuffer | null): Stream {
		const stream = new Stream();
		stream._reader = reader;
		stream._buffer = buffer ? new Uint8Array(buffer) : null;
		return stream;
	}

	get native() {
		return this._reader;
	}

	get android() {
		return undefined;
	}

	get ios() {
		return undefined;
	}

	/** Up to `maxLength` bytes, or null at the end of the content. */
	read(maxLength = 65536): ArrayBuffer | null {
		if (this._reader) {
			return this._reader.read(maxLength);
		}
		const buffer = this._buffer;
		if (!buffer || this._offset >= buffer.length) {
			return null;
		}
		const end = Math.min(buffer.length, this._offset + Math.max(1, maxLength));
		const chunk = buffer.slice(this._offset, end).buffer;
		this._offset = end;
		return chunk;
	}

	close() {
		this._reader?.close();
		this._buffer = null;
	}
}

function resolveFile(mimeType: string, file: string): string | null {
	if (file.startsWith('file:')) {
		let path = decodeURIComponent(file.substring(file.startsWith('file://') ? 7 : 5));
		if (path.length > 2 && path.charCodeAt(0) === 47 && path.charCodeAt(2) === 58) {
			path = path.substring(1);
		}
		return path;
	}
	if (file.startsWith('res://')) {
		const resource = file.substring(6);
		return joinPath(appPath(), resource.lastIndexOf('.') > 0 ? resource : `${resource}.${getExtension(mimeType)}`);
	}
	if (file.startsWith('~')) {
		return joinPath(appPath(), file.substring(1));
	}
	if (file.startsWith('/') || file.startsWith('\\') || (file.length > 2 && file.charCodeAt(1) === 58)) {
		return file;
	}
	return null;
}

export class Blob {
	private _native: NSCBlob | null = null;
	private _props: any = null;
	private _propsText: string | null = null;
	/** The collection whose database stores the blob, for reading it back. */
	private _source: Collection | null = null;

	static _stored(props: any, source: Collection | null): Blob {
		const blob = new Blob();
		blob._props = props;
		blob._source = source;
		return blob;
	}

	private static _fromNativeBlob(native: NSCBlob): Blob {
		const blob = new Blob();
		blob._native = native;
		const props = native.properties();
		if (props !== null) {
			blob._propsText = props;
			blob._props = JSON.parse(props);
		}
		return blob;
	}

	static fromFile(mimeType: string, file: string): Blob | null {
		if (typeof file !== 'string') {
			return null;
		}
		const path = resolveFile(mimeType, file);
		if (path === null) {
			return null;
		}
		try {
			return Blob._fromNativeBlob(Native.NSCBlob.fromFile(mimeType, path));
		} catch (e) {
			return null;
		}
	}

	static fromBytes(mimeType: string, content: any): Blob | null {
		try {
			return Blob._fromNativeBlob(Native.NSCBlob.fromData(mimeType, toBytes(content)));
		} catch (e) {
			return null;
		}
	}

	static fromNative(blob: any): Blob | null {
		if (blob instanceof Blob) {
			return blob;
		}
		if (blob instanceof Native.NSCBlob) {
			return Blob._fromNativeBlob(blob);
		}
		return null;
	}

	get native() {
		return this._native;
	}

	get android() {
		return undefined;
	}

	get ios() {
		return undefined;
	}

	private get _propertiesText(): string {
		return this._propsText ?? (this._propsText = JSON.stringify(this._props));
	}

	get content(): ArrayBuffer | null {
		if (this._native) {
			return this._native.content();
		}
		if (this._source && this._props) {
			return this._source.native.blobContent(this._propertiesText);
		}
		return null;
	}

	get contentStream(): Stream | null {
		if (!this._native && this._source && this._props) {
			const reader = this._source.native.openBlob(this._propertiesText);
			return reader ? Stream._create(reader, null) : null;
		}
		const content = this.content;
		return content ? Stream._create(null, content) : null;
	}

	get contentType(): string {
		if (this._props) {
			return this._props.content_type ?? null;
		}
		return this._native ? this._native.contentType : null;
	}

	get length(): number {
		if (this._props) {
			return this._props.length ?? 0;
		}
		return this._native ? this._native.length : 0;
	}

	get digest(): string {
		return this._props ? (this._props.digest ?? null) : null;
	}

	get properties(): Map<string, any> {
		const map = new Map<string, any>();
		const props = this._props ?? this._pendingProps();
		if (props) {
			for (const key of Object.keys(props)) {
				map.set(key, props[key]);
			}
		}
		return map;
	}

	private _pendingProps(): any {
		if (!this._native) {
			return null;
		}
		return { '@type': 'blob', content_type: this._native.contentType, length: this._native.length };
	}

	private _install(target: Collection) {
		let native = this._native;
		if (native === null) {
			const content = this.content;
			if (content === null) {
				throw new Error('The blob content is not available');
			}
			native = this._native = Native.NSCBlob.fromData(this.contentType ?? 'application/octet-stream', new Uint8Array(content));
		}
		const text = target.native.saveBlob(native);
		this._propsText = text;
		this._props = JSON.parse(text);
		this._source = target;
	}

	toJSON(): any {
		const target = saveTarget;
		if (target !== null && (this._source === null || this._source._db !== target._db)) {
			this._install(target);
		}
		return this._props ?? this._pendingProps();
	}
}
