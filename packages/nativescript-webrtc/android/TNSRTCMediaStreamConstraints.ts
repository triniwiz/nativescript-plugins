import { TNSRTCMediaStreamConstraintsBase } from '../base/TNSRTCMediaStreamConstraintsBase';

declare var com;

function toNative(value: any) {
    if (typeof value !== 'object') return !!value;
    return new com.google.gson.Gson().fromJson(JSON.stringify(value), java.util.Map.class);
}

/**
 * `audio`/`video` take booleans or web-style track constraints; `deviceId`, `facingMode`, `width`,
 * `height` and `frameRate` are honoured, as plain values or `{ exact | ideal | max | min }`.
 */
export class TNSRTCMediaStreamConstraints extends TNSRTCMediaStreamConstraintsBase {
    private _mediaStreamConstraints;
    readonly audio: boolean;
    readonly video: boolean;

    constructor(audio: any, video: any) {
        super(audio, video);
        if (audio == null && video == null) {
            video = true;
        }
        this.audio = audio != null && audio !== false;
        this.video = video != null && video !== false;
        this._mediaStreamConstraints = new io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamConstraints(toNative(this.audio ? audio : false), toNative(this.video ? video : false));
    }

    public get instance() {
        return this._mediaStreamConstraints;
    }

    public get android() {
        return null;
    }
}
