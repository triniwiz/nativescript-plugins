import { toDomError } from './errors';

export function statsListener(resolve: (stats: Array<Record<string, any>>) => void, reject: (error: Error) => void) {
    return new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.StatsListener({
        onSuccess(json: string): void {
            resolve(JSON.parse(json));
        },
        onError(error: string): void {
            reject(toDomError(error));
        },
    });
}
