import { TNSSessionSettings, TNSStreamVideoType } from '../common';
import { TNSPublisher } from '../publisher';
import { TNSSubscriber } from '../subscriber';

export * from '../common';
import { Observable } from '@nativescript/core';
export declare class TNSConnection {
	readonly connectionId: string;
	readonly creationTime: Date;
	readonly data: string;
	readonly android: any;
	readonly ios: any;
}

export declare class TNSStream {
	readonly android: any;
	readonly ios: any;
	readonly connection: TNSConnection;
	readonly creationTime: Date;
	readonly hasAudio: boolean;
	readonly hasVideo: boolean;
	readonly name: string;

	readonly session: TNSSession;

	readonly streamId: string;

	readonly videoDimensions: { width: number; height: number };

	readonly videoType: TNSStreamVideoType;
}

export declare class TNSSessionCapabilities {
	readonly android: any;
	readonly ios: any;
	readonly canForceMute: boolean;

	readonly canPublish: boolean;

	readonly canSubscribe: boolean;
}

export declare class TNSSession extends Observable {
	static initSession(apiKey: string, sessionId: string, settings?: TNSSessionSettings): TNSSession;

	readonly sessionId: string;
	connect(token: string): void;
	disconnect(): void;

	forceMuteAll(excludedStreams: TNSStream[]): void;

	forceMuteStream(stream: TNSStream): void;

	readonly capabilities: TNSSessionCapabilities;

	publish(publisher: TNSPublisher): void;

	unpublish(publisher: TNSPublisher): void;

	subscribe(subscriber: TNSSubscriber): void;

	unsubscribe(subscriber: TNSSubscriber): void;

	readonly android: any;
	readonly ios: any;
}
