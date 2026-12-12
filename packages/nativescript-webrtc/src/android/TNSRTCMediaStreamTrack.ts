import { TNSRTCMediaStreamTrackBase } from '../base/TNSRTCMediaStreamTrackBase';
import { TNSMediaTrackConstraints } from '../core/TNSMediaTrackConstraints';
import { TNSRTCMediaTrackSettings } from './TNSRTCMediaTrackSettings';
import { toDomError } from './errors';

export class TNSRTCMediaStreamTrack extends TNSRTCMediaStreamTrackBase {
    private _mediaStreamTrack;
    private _mediaStreamTrackSettings;

    constructor(mediaStreamTrack: any) {
        super(mediaStreamTrack);
        this._mediaStreamTrack = mediaStreamTrack;
        this._mediaStreamTrackSettings = TNSRTCMediaTrackSettings.fromNative(mediaStreamTrack.getSettings());
    }

    get id(): string {
        return this._mediaStreamTrack.getId();
    }

    get enabled(): boolean {
        return this._mediaStreamTrack.getEnabled();
    }

    set enabled(enabled: boolean) {
        this._mediaStreamTrack.setEnabled(enabled);
    }

    get kind(): string {
        return this._mediaStreamTrack.getKind() ?? '';
    }

    get label(): string {
        return this._mediaStreamTrack.getLabel();
    }

    get readyState(): string {
        return this._mediaStreamTrack.getReadyState();
    }

    get mute(): boolean {
        return this._mediaStreamTrack.getMute();
    }

    get android() {
        return this._mediaStreamTrack.getMediaStreamTrack();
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

    get settings(): TNSRTCMediaTrackSettings {
        return this._mediaStreamTrackSettings;
    }

    stop() {
        this._mediaStreamTrack.stop();
    }

    /** Remote tracks throw `NotSupportedError`. */
    clone(): TNSRTCMediaStreamTrack {
        try {
            return TNSRTCMediaStreamTrack.fromNative(this._mediaStreamTrack.cloneTrack());
        } catch (e) {
            throw toDomError(e);
        }
    }

    static fromNative(mediaStreamTrack: any): TNSRTCMediaStreamTrack {
        if (!mediaStreamTrack) return null;
        if (mediaStreamTrack instanceof io.github.triniwiz.plugins.webrtc.NSCRTCVideoTrack) return new TNSRTCVideoTrack(mediaStreamTrack);
        if (mediaStreamTrack instanceof io.github.triniwiz.plugins.webrtc.NSCRTCAudioTrack) return new TNSRTCAudioTrack(mediaStreamTrack);
        return new TNSRTCMediaStreamTrack(mediaStreamTrack);
    }
}

function constraintValue(value: any) {
    if (Array.isArray(value)) value = value[0];
    return value && typeof value === 'object' ? value.exact ?? value.ideal ?? value.max ?? value.min : value;
}

export class TNSRTCVideoTrack extends TNSRTCMediaStreamTrack {
    private _videoTrack;

    constructor(track) {
        super(track);
        this._videoTrack = track;
    }

    public static fromNative(track) {
        return track ? new TNSRTCVideoTrack(track) : null;
    }

    public get android() {
        return this._videoTrack.getVideoTrack();
    }

    public get instance() {
        return this._videoTrack;
    }

    public applyConstraints(constraints: TNSMediaTrackConstraints): Promise<any> {
        return new Promise((resolve, reject) => {
            const nativeMap = new java.util.HashMap<string, any>();
            for (const key of ['facingMode', 'width', 'height', 'frameRate']) {
                const value = constraintValue(constraints?.[key]);
                if (value == null) continue;
                nativeMap.put(key, typeof value === 'number' ? java.lang.Double.valueOf(value) : String(value));
            }
            this._videoTrack.applyConstraints(
                new io.github.triniwiz.plugins.webrtc.NSCRTCMediaTrackConstraints(nativeMap),
                new io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack.NSCRTCMediaStreamTrackListener({
                    onSuccess(): void {
                        resolve(undefined);
                    },
                    onError(error: string): void {
                        reject(toDomError(error));
                    },
                })
            );
        });
    }
}

export class TNSRTCAudioTrack extends TNSRTCMediaStreamTrack {
    private _audioTrack;

    constructor(track) {
        super(track);
        this._audioTrack = track;
    }

    public static fromNative(track) {
        return track ? new TNSRTCAudioTrack(track) : null;
    }

    public get android() {
        return this._audioTrack.getAudioTrack();
    }

    public get instance() {
        return this._audioTrack;
    }

    public set volume(volume: number) {
        this._audioTrack.setVolume(volume);
    }

    public applyConstraints(constraints: TNSMediaTrackConstraints): Promise<any> {
        return Promise.resolve();
    }
}
