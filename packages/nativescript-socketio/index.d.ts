import { Common } from './common';

export interface SocketOptions {
	query?: { [key: string]: any } | string;
	auth?: { [key: string]: any };
	cookie?: string;
	extraHeaders?: { [key: string]: string };
	transports?: Array<'websocket' | 'polling'>;
	forceWebsockets?: boolean;
	forcePolling?: boolean;
	path?: string;
	secure?: boolean;
	forceNew?: boolean;
	reconnection?: boolean;
	reconnects?: boolean;
	reconnectionAttempts?: number;
	reconnectAttempts?: number;
	/** Milliseconds. */
	reconnectionDelay?: number;
	/** Milliseconds. */
	reconnectWait?: number;
	/** Milliseconds. */
	reconnectionDelayMax?: number;
	/** Milliseconds. */
	reconnectWaitMax?: number;
	randomizationFactor?: number;
	/** Android only. */
	timeout?: number;
	/** Android only. */
	upgrade?: boolean;
	/** Android only. */
	rememberUpgrade?: boolean;
	/** iOS only. */
	compress?: boolean;
	/** iOS only. */
	log?: boolean;
	debug?: boolean;
}

export declare class SocketIO extends Common {
	protected socket: any;
	constructor(url: string, options?: SocketOptions);
	constructor(...args: any[]);
	connect(): void;
	disconnect(): void;
	readonly connected: boolean;
	on(event: string, callback: (...payload: any[]) => void): () => void;
	once(event: string, callback: (...payload: any[]) => void): () => void;
	off(event: string): void;
	emit(event: string, ...payload: any[]): void;
	joinNamespace(nsp: string): SocketIO;
	leaveNamespace(): void;
}
export declare function serialize(data: any): any;
export declare function deserialize(data: any): any;
export declare function connect(uri: string, options?: SocketOptions): SocketIO;
