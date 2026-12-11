export abstract class TNSRTCMediaStreamTrackBase {
    public abstract id: string;

    public abstract enabled: boolean;

    public abstract kind: string;

    public abstract mute: boolean;

    public abstract dispose(): void;

    public abstract readyState: string;

    constructor(mediaStreamTrack: any) {
    }
}
