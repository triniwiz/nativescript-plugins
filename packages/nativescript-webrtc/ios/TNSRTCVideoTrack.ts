import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSMediaTrackConstraints } from '../core/TNSMediaTrackConstraints';
import { toDomError } from './utils';

export class TNSRTCVideoTrack extends TNSRTCMediaStreamTrack {
    private _videoTrack;

    constructor(track) {
        super(track);
        this._videoTrack = track;
    }

    public static fromNative(track) {
        return track ? new TNSRTCVideoTrack(track) : null;
    }

    public get ios() {
        return this._videoTrack.videoTrack;
    }

    public get instance() {
        return this._videoTrack;
    }

    public applyConstraints(constraints: TNSMediaTrackConstraints): Promise<any> {
        return new Promise((resolve, reject) => {
            const obj = {};
            let facingMode: any = constraints?.facingMode;
            if (facingMode && typeof facingMode === 'object') {
                facingMode = Array.isArray(facingMode) ? facingMode[0] : (facingMode.exact ?? facingMode.ideal);
            }
            if (facingMode) {
                obj['facingMode'] = facingMode;
            }
            const nativeConstraints = NSCRTCMediaTrackConstraints.alloc().initWithConstraints(obj as any);
            this._videoTrack.applyConstraintsWithConstraintsListener(nativeConstraints, (error) => {
                if (error) {
                    reject(toDomError(error));
                } else {
                    resolve(undefined);
                }
            });
        });
    }
}

TNSRTCMediaStreamTrack._register('video', (track) => new TNSRTCVideoTrack(track));
