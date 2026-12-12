import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSMediaTrackConstraints } from '../core/TNSMediaTrackConstraints';

export class TNSRTCAudioTrack extends TNSRTCMediaStreamTrack {

    private _audioTrack;

    constructor(track) {
        super(track);
        this._audioTrack = track;
    }

    public static fromNative(track) {
        return track ? new TNSRTCAudioTrack(track) : null;
    }

    public get ios() {
        return this._audioTrack.audioTrack;
    }

    public get instance() {
        return this._audioTrack;
    }

    public get volume(): number {
        return this._audioTrack.volume;
    }

    public set volume(volume: number) {
        this._audioTrack.volume = volume;
    }

    public applyConstraints(constraints: TNSMediaTrackConstraints): Promise<any> {
        return Promise.resolve();
    }
}

TNSRTCMediaStreamTrack._register('audio', (track) => new TNSRTCAudioTrack(track));
