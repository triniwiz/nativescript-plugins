import { TNSRTCIceServerBase } from '../base/TNSRTCIceServerBase';

export class TNSRTCIceServer extends TNSRTCIceServerBase {

    constructor(urls: Array<string> | string, username?: string, credential?: string) {
        const list = Array.isArray(urls) ? urls : [urls];
        super(list, username, credential);
        const array = Array.create('java.lang.String', list.length);
        for (let i = 0; i < list.length; i++) {
            array[i] = String(list[i]);
        }
        if (username == null && credential == null) {
            this.server = new io.github.triniwiz.plugins.webrtc.NSCRTCIceServer(array);
        } else {
            this.server = new io.github.triniwiz.plugins.webrtc.NSCRTCIceServer(array, username ?? null, credential ?? null);
        }
    }

    public get credential(): string {
        return this.server.getCredential();
    }

    public set credential(value: string) {
        this.server.setCredential(value);
    }


    public toWebRtc() {
        return this.server.toWebRtc();
    }

    public get iceServer() {
        return this.server.getIceServer();
    }

    public get android() {
        return this.iceServer;
    }

    public get instance() {
        return this.server;
    }

    public set credentialType(credentialType: any) {
    }

    public get credentialType() {
        return null;
    }

    public set urls(urls: Array<String>) {
        this.server.setUrls(urls as any);
    }

    public get urls() {
        return this.server.getUrls() as any;
    }

    public get username() {
        return this.server.getUsername();
    }

    public set username(username: string) {
        this.server.setUsername(username);
    }

}
