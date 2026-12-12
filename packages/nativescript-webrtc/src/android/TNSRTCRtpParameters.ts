import { TNSRTCRtpParametersBase } from '../base/TNSRTCRtpParametersBase';

export interface TNSRTCRtpParametersData {
    codecs: { payloadType: number; mimeType: string; clockRate?: number; channels?: number }[];
    /** Matched to the sender's encodings by index in `setParameters`. */
    encodings: { rid?: string; active?: boolean; maxBitrate?: number; maxFramerate?: number; scaleResolutionDownBy?: number; priority?: string; scalabilityMode?: string }[];
    rtcpCname: string;
    rtcpReducedSize: boolean;
}

export class TNSRTCRtpParameters extends TNSRTCRtpParametersBase {
    private _parameters;
    private _data: TNSRTCRtpParametersData;

    private constructor(parameters) {
        super(parameters);
        this._parameters = parameters;
    }

    public static fromNative(parameters) {
        return parameters ? new TNSRTCRtpParameters(parameters) : null;
    }

    /** Plain values; edits to these are what `TNSRTCRtpSender.setParameters` applies. */
    get data(): TNSRTCRtpParametersData {
        if (!this._data) {
            this._data = JSON.parse(this._parameters.toJSON());
        }
        return this._data;
    }

    get codecs() {
        return this.data.codecs;
    }

    get encodings() {
        return this.data.encodings;
    }

    get rtcpCname(): string {
        return this.data.rtcpCname;
    }

    get rtcpReducedSize(): boolean {
        return this.data.rtcpReducedSize;
    }

    get android() {
        return this._parameters.getParameters();
    }

    get instance() {
        return this._parameters;
    }
}
