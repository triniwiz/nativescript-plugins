import { Application, Utils } from '@nativescript/core';
import { TNSRTCMediaStreamConstraints } from './TNSRTCMediaStreamConstraints';
import { TNSRTCMediaStream } from './TNSRTCMediaStream';
import { TNSMediaDevicesInfo } from '../core/TNSMediaDevicesInfo';

export class TNSRTCMediaDevices {
    public static getUserMedia(constraints: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
        return new Promise((resolve, reject) => {
            io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.getUserMedia(Utils.android.getApplicationContext(), constraints.instance, new io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.GetUserMediaListener({
                onError(error: string): void {
                    reject(error);
                }, onSuccess(stream: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void {
                    resolve(TNSRTCMediaStream.fromNative(stream));
                }
            }));
        });
    }

    public static getDisplayMedia(constraints: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
        return new Promise((resolve, reject) => {
            io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.getDisplayMedia(Application.android.foregroundActivity, constraints.instance, new io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.GetUserMediaListener({
                onError(error: string): void {
                    reject(error);
                }, onSuccess(stream: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void {
                    resolve(TNSRTCMediaStream.fromNative(stream));
                }
            }));
        });
    }

    public static enumerateDevices(): Promise<TNSMediaDevicesInfo[]> {
        return new Promise((resolve,reject)=>{
         const info = io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.enumerateDevices(Application.android.foregroundActivity);
         const size = info.size();
         const devices: TNSMediaDevicesInfo[] = [] ;
         for(let i = 0; i < size;i++){
             try{
                 const device = JSON.parse(info.get(i));
                 devices.push(
                     new TNSMediaDevicesInfo(device.deviceId, device.groupId, device.kind, device.label)
                 )
             }catch(e){}
         }
         resolve(devices);
        })
     }
}
