// couchbase.node (src-native/desktop). Errors carry `code`: `<domain>.<code>`, e.g. `CouchbaseLite.8`.

export declare class NSCListenerToken {
	private constructor();
	readonly active: boolean;
	remove(): void;
}

export declare class NSCBlob {
	private constructor();
	static fromData(contentType: string, data: Uint8Array): NSCBlob;
	/** Streamed into the database when saved. */
	static fromFile(contentType: string, path: string): NSCBlob;
	readonly contentType: string;
	readonly length: number;
	/** Metadata JSON; null for a file blob that hasn't been saved. */
	properties(): string | null;
	content(): ArrayBuffer;
}

export declare class NSCBlobReader {
	private constructor();
	/** Null at the end of the stream. */
	read(maxLength?: number): ArrayBuffer | null;
	close(): void;
}

export declare class NSCCollection {
	private constructor();
	readonly name: string;
	readonly scopeName: string;
	readonly count: number;
	/** `<revisionID>\n<properties JSON>`, or null. */
	getDocument(id: string): string | null;
	/** The new revision ID, or null on a conflict. */
	save(id: string, json: string, concurrency: number, revisionId: string | null): string | null;
	/** False on a FailOnConflict conflict. */
	delete(id: string, concurrency: number, revisionId: string | null): boolean;
	purge(id: string): void;
	getDocumentExpiration(id: string): number | null;
	setDocumentExpiration(id: string, expiration: number | null): void;
	/** Comma separated SQL++ expressions. */
	createValueIndex(name: string, expressions: string): void;
	createFullTextIndex(name: string, expressions: string, ignoreAccents: boolean, language: string | null): void;
	deleteIndex(name: string): void;
	indexNames(): string[];
	addChangeListener(callback: (documentIDs: string[]) => void): NSCListenerToken;
	addDocumentChangeListener(id: string, callback: (documentID: string) => void): NSCListenerToken;
	/** Stores the blob in the collection's database; returns its metadata JSON. */
	saveBlob(blob: NSCBlob): string;
	blobContent(properties: string): ArrayBuffer | null;
	openBlob(properties: string): NSCBlobReader | null;
}

export declare class NSCQuery {
	private constructor();
	/** Every row as a JSON array of objects keyed by column name. */
	execute(): string;
	columnNames(): string[];
	explain(): string;
	setParameters(parameters: string | null): void;
	addChangeListener(callback: (results: string | Error) => void): NSCListenerToken;
}

export declare class NSCDatabase {
	constructor(name: string, directory?: string | null);
	readonly name: string;
	readonly path: string;
	close(): void;
	delete(): void;
	beginTransaction(): void;
	endTransaction(commit: boolean): void;
	defaultCollection(): NSCCollection;
	getCollection(name: string, scope?: string | null): NSCCollection | null;
	createCollection(name: string, scope?: string | null): NSCCollection;
	deleteCollection(name: string, scope?: string | null): void;
	scopeNames(): string[];
	collectionNames(scope?: string | null): string[];
	/** `language`: 1 SQL++ (default), 0 the JSON query schema. */
	createQuery(query: string, language?: number): NSCQuery;
}

export interface NativeReplicatorStatus {
	/** 0 stopped, 1 offline, 2 connecting, 3 idle, 4 busy. */
	activity: number;
	complete: number;
	documentCount: number;
	error: Error | null;
}

export interface NativeReplicatedDocuments {
	push: boolean;
	documents: { id: string; flags: number; scope: string; collection: string; error: Error | null }[];
}

export declare class NSCReplicator {
	/** `type`: 0 push and pull, 1 push, 2 pull. */
	constructor(url: string, type: number, continuous: boolean);
	addCollection(collection: NSCCollection, channels?: string[] | null, documentIds?: string[] | null): void;
	setBasicAuth(username: string, password: string): void;
	setSessionAuth(sessionId: string, cookieName?: string | null): void;
	setHeaders(headers: string): void;
	setAutoPurge(enabled: boolean): void;
	setHeartbeat(seconds: number): void;
	setMaxAttempts(attempts: number): void;
	setMaxAttemptWaitTime(seconds: number): void;
	setAcceptParentDomainCookies(accept: boolean): void;
	setPinnedServerCertificate(certificate: Uint8Array): void;
	create(): void;
	start(resetCheckpoint?: boolean): void;
	stop(): void;
	readonly status: NativeReplicatorStatus;
	addChangeListener(callback: (status: NativeReplicatorStatus) => void): NSCListenerToken;
	addDocumentListener(callback: (event: NativeReplicatedDocuments) => void): NSCListenerToken;
}

export interface NativeModule {
	version(): string;
	newDocumentId(): string;
	NSCDatabase: typeof NSCDatabase;
	NSCCollection: typeof NSCCollection;
	NSCQuery: typeof NSCQuery;
	NSCBlob: typeof NSCBlob;
	NSCBlobReader: typeof NSCBlobReader;
	NSCReplicator: typeof NSCReplicator;
	NSCListenerToken: typeof NSCListenerToken;
}

export declare const Native: NativeModule;
