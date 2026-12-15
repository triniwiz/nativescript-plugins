import { Observable, View } from '@nativescript/core';
import { TNSCameraCaptureFrameRate, TNSCameraCaptureResolution, TNSScaleStyle } from '../common';

export declare class TNSPublisherView extends View {
	constructor(view);
}

export declare class TNSPublisher extends Observable {
	readonly view: TNSPublisherView;
	readonly android: any;
	readonly ios: any;
	static initPublisher(name?: string, resolution?: TNSCameraCaptureResolution, fps?: TNSCameraCaptureFrameRate): TNSPublisher;
	scale: TNSScaleStyle;
	publishVideo: boolean;
	publishAudio: boolean;
	cycleCamera(): void;
}
