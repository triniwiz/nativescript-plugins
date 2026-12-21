export interface TNSRTCRtpCodecCapability {
    mimeType: string;
    clockRate: number;
    channels?: number;
    sdpFmtpLine?: string;
}

export interface TNSRTCRtpHeaderExtensionCapability {
    uri: string;
}

export interface TNSRTCRtpCapabilities {
    codecs: TNSRTCRtpCodecCapability[];
    headerExtensions: TNSRTCRtpHeaderExtensionCapability[];
}

export function capabilitiesFromJSON(json: string | null): TNSRTCRtpCapabilities | null {
    return json ? JSON.parse(json) : null;
}
