import { TNSRTCRtpParametersBase } from '../base/TNSRTCRtpParametersBase';

export interface TNSRTCRtpCodec {
    payloadType: number;
    mimeType: string;
    clockRate?: number;
    channels?: number;
}

export interface TNSRTCRtpCodecCapability {
    mimeType: string;
    clockRate: number;
    channels?: number;
    sdpFmtpLine?: string;
}

export interface TNSRTCRtpCapabilities {
    codecs: TNSRTCRtpCodecCapability[];
    headerExtensions: { uri: string }[];
}

/** Matched to the sender's encodings by index in `setParameters`. */
export interface TNSRTCRtpEncoding {
    rid?: string;
    active?: boolean;
    maxBitrate?: number;
    maxFramerate?: number;
    scaleResolutionDownBy?: number;
    priority?: string;
    scalabilityMode?: string;
}

const PRIORITIES = ['very-low', 'low', 'medium', 'high'];

function readList(list: NSArray<any>, read: (item: any) => any): any[] {
    const out = [];
    const size = list ? list.count : 0;
    for (let i = 0; i < size; i++) {
        out.push(read(list.objectAtIndex(i)));
    }
    return out;
}

function readCodec(codec: any): TNSRTCRtpCodec {
    const out: TNSRTCRtpCodec = { payloadType: codec.payloadType, mimeType: `${codec.kind}/${codec.name}` };
    if (codec.clockRate != null) out.clockRate = codec.clockRate;
    if (codec.numChannels != null) out.channels = codec.numChannels;
    return out;
}

function readEncoding(encoding: any): TNSRTCRtpEncoding {
    const out: TNSRTCRtpEncoding = { active: encoding.isActive, priority: PRIORITIES[encoding.networkPriority] ?? 'low' };
    if (encoding.rid) out.rid = encoding.rid;
    if (encoding.maxBitrateBps != null) out.maxBitrate = encoding.maxBitrateBps;
    if (encoding.maxFramerate != null) out.maxFramerate = encoding.maxFramerate;
    if (encoding.scaleResolutionDownBy != null) out.scaleResolutionDownBy = encoding.scaleResolutionDownBy;
    if (encoding.scalabilityMode) out.scalabilityMode = encoding.scalabilityMode;
    return out;
}

function writeEncoding(target: any, encoding: TNSRTCRtpEncoding) {
    if (encoding.active != null) target.isActive = !!encoding.active;
    target.maxBitrateBps = encoding.maxBitrate ?? null;
    target.maxFramerate = encoding.maxFramerate ?? null;
    target.scaleResolutionDownBy = encoding.scaleResolutionDownBy ?? null;
    if (encoding.priority != null) {
        const priority = PRIORITIES.indexOf(encoding.priority);
        if (priority !== -1) target.networkPriority = priority;
    }
    if (encoding.scalabilityMode !== undefined) target.scalabilityMode = encoding.scalabilityMode;
}

export class TNSRTCRtpParameters extends TNSRTCRtpParametersBase {
    private _parameters: NSCRTCRtpParameters;
    private _codecs: TNSRTCRtpCodec[];
    private _encodings: TNSRTCRtpEncoding[];

    private constructor(parameters: NSCRTCRtpParameters) {
        super(parameters);
        this._parameters = parameters;
    }

    public static fromNative(parameters: NSCRTCRtpParameters) {
        return parameters ? new TNSRTCRtpParameters(parameters) : null;
    }

    get codecs(): TNSRTCRtpCodec[] {
        if (!this._codecs) {
            this._codecs = readList(this.ios.codecs, readCodec);
        }
        return this._codecs;
    }

    /** Edits to these objects are applied by `TNSRTCRtpSender.setParameters`. */
    get encodings(): TNSRTCRtpEncoding[] {
        if (!this._encodings) {
            this._encodings = readList(this.ios.encodings, readEncoding);
        }
        return this._encodings;
    }

    get rtcpCname(): string {
        return this.ios.rtcp?.cname ?? '';
    }

    get rtcpReducedSize(): boolean {
        return !!this.ios.rtcp?.isReducedSize;
    }

    /** Writes `encodings` onto the native parameters; returns false when the encoding count differs. */
    _apply(encodings: TNSRTCRtpEncoding[]): boolean {
        const native = this.ios.encodings;
        const size = native ? native.count : 0;
        if (!Array.isArray(encodings) || encodings.length !== size) {
            return false;
        }
        for (let i = 0; i < size; i++) {
            writeEncoding(native.objectAtIndex(i), encodings[i] ?? {});
        }
        return true;
    }

    get ios(): any {
        return this._parameters.parameters;
    }

    get android() {
        return null;
    }

    get instance() {
        return this._parameters;
    }
}
