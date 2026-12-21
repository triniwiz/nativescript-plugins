import { TNSRTCMediaStreamTrackBase } from '../base/TNSRTCMediaStreamTrackBase';
import { TNSRTCMediaTrackSettings } from './TNSRTCMediaTrackSettings';

type TrackFactory = (track: NSCRTCMediaStreamTrack) => TNSRTCMediaStreamTrack;

// TNSRTCVideoTrack/TNSRTCAudioTrack extend this class, so they register themselves instead of being imported here.
const factories: { [kind: string]: TrackFactory } = {};

export class TNSRTCMediaStreamTrack extends TNSRTCMediaStreamTrackBase {
    private _mediaStreamTrack: NSCRTCMediaStreamTrack;

    constructor(mediaStreamTrack: any) {
        super(mediaStreamTrack);
        this._mediaStreamTrack = mediaStreamTrack;
    }

    static _register(kind: string, factory: TrackFactory) {
        factories[kind] = factory;
    }

    get id(): string {
        return this._mediaStreamTrack.id;
    }

    get enabled(): boolean {
        return this._mediaStreamTrack.enabled;
    }

    set enabled(enabled: boolean) {
        this._mediaStreamTrack.enabled = enabled;
    }

    get kind(): string {
        return this._mediaStreamTrack.kind;
    }

    get label(): string {
        return this._mediaStreamTrack.label;
    }

    get readyState(): string {
        return this._mediaStreamTrack.readyState;
    }

    get mute(): boolean {
        return this._mediaStreamTrack.mute;
    }

    get ios() {
        return this._mediaStreamTrack.mediaStreamTrack;
    }

    get android() {
        return null;
    }

    get instance() {
        return this._mediaStreamTrack;
    }

    get mediaStreamTrack() {
        return this._mediaStreamTrack;
    }

    dispose(): void {
        this._mediaStreamTrack.dispose();
    }

    stop(): void {
        this._mediaStreamTrack.stop();
    }

    clone(): TNSRTCMediaStreamTrack {
        return TNSRTCMediaStreamTrack.fromNative(this._mediaStreamTrack.clone());
    }

    get settings(): TNSRTCMediaTrackSettings {
        return TNSRTCMediaTrackSettings.fromNative(this._mediaStreamTrack.settings);
    }

    static fromNative(mediaStreamTrack: any): TNSRTCMediaStreamTrack {
        if (!mediaStreamTrack) return null;
        const factory = factories[mediaStreamTrack.kind];
        return factory ? factory(mediaStreamTrack) : new TNSRTCMediaStreamTrack(mediaStreamTrack);
    }
}
