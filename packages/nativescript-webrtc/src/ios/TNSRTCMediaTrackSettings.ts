export class TNSRTCMediaTrackSettings {
    private _mediaTrackSettings;

    protected constructor(settings) {
        this._mediaTrackSettings = settings;
    }

    public static fromNative(settings) {
        return new TNSRTCMediaTrackSettings(settings ?? {});
    }


    public get width(): number {
        return this._mediaTrackSettings.width ?? 0;
    }

    public get height(): number {
        return this._mediaTrackSettings.height ?? 0;
    }

    public get frameRate(): number {
        return this._mediaTrackSettings.frameRate ?? 0;
    }

    public get aspectRatio(): number {
        return this._mediaTrackSettings.aspectRatio ?? 0;
    }

    public get facingMode(): string {
        return this._mediaTrackSettings.facingMode || null;
    }

    public get deviceId(): string {
        return this._mediaTrackSettings.deviceId || null;
    }

    public get groupId(): string {
        return null;
    }

    public get displaySurface(): string {
        return null;
    }
}
