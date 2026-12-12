import { TNSRTCMediaStreamConstraints } from './TNSRTCMediaStreamConstraints';
import { TNSRTCMediaStream } from './TNSRTCMediaStream';
import { TNSMediaDevicesInfo } from '../core/TNSMediaDevicesInfo';
import { toDomError } from './utils';

function toNativeConstraints(constraints: TNSRTCMediaStreamConstraints | { audio?: any; video?: any }) {
    if (constraints instanceof TNSRTCMediaStreamConstraints) {
        return constraints.instance;
    }
    return new TNSRTCMediaStreamConstraints(constraints?.audio, constraints?.video).instance;
}

export class TNSRTCMediaDevices {
    /** Requests camera/microphone access as needed; rejects with NotAllowedError, NotFoundError, OverconstrainedError or NotReadableError. */
    public static getUserMedia(constraints: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
        return new Promise((resolve, reject) => {
            NSCRTCMediaDevices.getUserMediaWithConstraintsListener(toNativeConstraints(constraints), (stream: NSCRTCMediaStream, error) => {
                if (error) {
                    reject(toDomError(error));
                } else {
                    resolve(TNSRTCMediaStream.fromNative(stream));
                }
            });
        });
    }

    public static getDisplayMedia(constraints: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
        return new Promise((resolve, reject) => {
            NSCRTCMediaDevices.getDisplayMediaWithConstraintsListener(toNativeConstraints(constraints), (stream: NSCRTCMediaStream, error) => {
                if (error) {
                    reject(toDomError(error, 'NotAllowedError'));
                } else {
                    resolve(TNSRTCMediaStream.fromNative(stream));
                }
            });
        });
    }

    public static enumerateDevices(): Promise<TNSMediaDevicesInfo[]> {
       return new Promise((resolve,reject)=>{
        const info = NSCRTCMediaDevices.enumerateDevices();
        const size = info.count;
        const devices: TNSMediaDevicesInfo[] = [] ;
        for(let i = 0; i < size;i++){
            try{
                const device = JSON.parse(info.objectAtIndex(i));
                devices.push(
                    new TNSMediaDevicesInfo(device.deviceId, device.groupId, device.kind, device.label)
                )
            }catch(e){}
        }
        resolve(devices);
       })
    }
}
