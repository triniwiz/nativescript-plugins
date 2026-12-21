function unsupported(name: string): never {
    throw new Error(`${name} is only available on Linux, Windows and Xbox`);
}

export class TNSRTCVideoSource {
    constructor(..._args: any[]) {
        unsupported('TNSRTCVideoSource');
    }
}

export class TNSRTCAudioSource {
    constructor(..._args: any[]) {
        unsupported('TNSRTCAudioSource');
    }
}

export class TNSRTCVideoFrameReader {
    constructor(..._args: any[]) {
        unsupported('TNSRTCVideoFrameReader');
    }
}
