import { Observable, View } from '@nativescript/core';
import { TNSScaleStyle } from '../common';
import { TNSStream } from '../session';
export declare class TNSSubscriberView extends View {
	constructor(view);
}

export declare class TNSSubscriber extends Observable {
	static initSubscriber(stream: TNSStream): TNSSubscriber;
	scale: TNSScaleStyle;
	subscribeToVideo: boolean;
	subscribeToAudio: boolean;
	readonly view: TNSSubscriberView;
	readonly android: any;
	readonly ios: any;
}
