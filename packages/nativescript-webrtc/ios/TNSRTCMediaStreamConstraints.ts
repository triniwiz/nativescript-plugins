import { TNSRTCMediaStreamConstraintsBase } from '../base/TNSRTCMediaStreamConstraintsBase';

const TRACK_KEYS = ['deviceId', 'width', 'height', 'frameRate', 'facingMode'];

/** W3C track constraints flattened to plain values (exact ?? ideal ?? max ?? min); `<key>Exact` marks required ones. */
function trackConstraints(value: any): boolean | NSDictionary<string, any> {
    if (value == null) return false;
    if (typeof value !== 'object') return !!value;
    const dict = NSMutableDictionary.new<string, any>();
    for (const key of TRACK_KEYS) {
        let v = value[key];
        if (Array.isArray(v)) {
            v = v[0];
        } else if (v && typeof v === 'object') {
            if (v.exact != null) {
                dict.setObjectForKey(true, key + 'Exact');
            }
            v = v.exact ?? v.ideal ?? v.max ?? v.min;
            if (Array.isArray(v)) v = v[0];
        }
        if (v != null) {
            dict.setObjectForKey(v, key);
        }
    }
    return dict;
}

export class TNSRTCMediaStreamConstraints extends TNSRTCMediaStreamConstraintsBase {
    private _mediaStreamConstraints: NSCRTCMediaStreamConstraints;

    constructor(audio: any, video: any) {
        super(audio, video);
        if (audio == null && video == null) {
            audio = false;
            video = true;
        }
        const a = trackConstraints(audio);
        const v = trackConstraints(video);
        if (typeof a === 'boolean' && typeof v === 'boolean') {
            this._mediaStreamConstraints = NSCRTCMediaStreamConstraints.alloc().initWithAudioVideo(a, v);
        } else if (typeof a === 'boolean') {
            this._mediaStreamConstraints = NSCRTCMediaStreamConstraints.alloc().initWithVideoDictVideo(a, v as NSDictionary<string, any>);
        } else if (typeof v === 'boolean') {
            this._mediaStreamConstraints = NSCRTCMediaStreamConstraints.alloc().initWithAudioDictVideo(a, v);
        } else {
            this._mediaStreamConstraints = NSCRTCMediaStreamConstraints.alloc().initWithAudioDictVideoDict(a, v);
        }
    }

    public get instance() {
        return this._mediaStreamConstraints;
    }

    public get android() {
        return null;
    }
}
