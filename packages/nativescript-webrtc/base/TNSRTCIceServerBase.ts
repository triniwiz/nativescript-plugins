export abstract class TNSRTCIceServerBase {

    server: any;

    protected constructor(urls: Array<string>, username?: string, credential?: string) {
    }


    public abstract toWebRtc(): void;

    public abstract readonly iceServer: any;

    public abstract readonly credentialType: any;

    public abstract urls: Array<String>;

    public abstract username: string;

}
