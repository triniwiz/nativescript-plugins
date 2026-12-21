import { Application, Utils } from '@nativescript/core';
import { TNSRTCMediaStreamConstraints } from './TNSRTCMediaStreamConstraints';
import { TNSRTCMediaStream } from './TNSRTCMediaStream';
import { TNSMediaDevicesInfo } from '../core/TNSMediaDevicesInfo';
import { domError, toDomError } from './errors';

const PERMISSION_REQUEST_CODE = 5180;

function isGranted(permission: string): boolean {
    return androidx.core.content.ContextCompat.checkSelfPermission(Utils.android.getApplicationContext(), permission) === android.content.pm.PackageManager.PERMISSION_GRANTED;
}

function requestPermissions(permissions: string[]): Promise<void> {
    const missing = permissions.filter((p) => !isGranted(p));
    if (!missing.length) {
        return Promise.resolve();
    }
    const activity = Application.android.foregroundActivity || Application.android.startActivity;
    if (!activity) {
        return Promise.reject(domError('NotAllowedError', 'No activity available to request permissions.'));
    }
    return new Promise<void>((resolve, reject) => {
        const onResult = (args: any) => {
            if (args.requestCode !== PERMISSION_REQUEST_CODE) return;
            Application.android.off(Application.android.activityRequestPermissionsEvent, onResult);
            if (missing.every(isGranted)) {
                resolve();
            } else {
                reject(domError('NotAllowedError', 'Permission denied.'));
            }
        };
        Application.android.on(Application.android.activityRequestPermissionsEvent, onResult);
        const array = Array.create(java.lang.String, missing.length);
        missing.forEach((p, i) => (array[i] = p));
        androidx.core.app.ActivityCompat.requestPermissions(activity, array, PERMISSION_REQUEST_CODE);
    });
}

export class TNSRTCMediaDevices {
    /** Asks for CAMERA and/or RECORD_AUDIO as needed before capturing. */
    public static getUserMedia(constraints: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
        const value = constraints instanceof TNSRTCMediaStreamConstraints ? constraints : new TNSRTCMediaStreamConstraints((constraints as any)?.audio, (constraints as any)?.video);
        if (!value.audio && !value.video) {
            return Promise.reject(new TypeError('At least one of audio and video must be requested.'));
        }
        const permissions: string[] = [];
        if (value.video) permissions.push(android.Manifest.permission.CAMERA);
        if (value.audio) permissions.push(android.Manifest.permission.RECORD_AUDIO);
        return requestPermissions(permissions).then(
            () =>
                new Promise<TNSRTCMediaStream>((resolve, reject) => {
                    io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.getUserMedia(
                        Utils.android.getApplicationContext(),
                        value.instance,
                        new io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.GetUserMediaListener({
                            onError(error: string): void {
                                reject(toDomError(error, 'NotReadableError'));
                            },
                            onSuccess(stream: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void {
                                resolve(TNSRTCMediaStream.fromNative(stream));
                            },
                        })
                    );
                })
        );
    }

    public static getDisplayMedia(constraints?: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
        const value = constraints instanceof TNSRTCMediaStreamConstraints ? constraints : new TNSRTCMediaStreamConstraints((constraints as any)?.audio ?? false, (constraints as any)?.video ?? true);
        const start = () =>
            new Promise<TNSRTCMediaStream>((resolve, reject) => {
                io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.getDisplayMedia(
                    Application.android.foregroundActivity,
                    value.instance,
                    new io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.GetUserMediaListener({
                        onError(error: string): void {
                            reject(toDomError(error, 'NotReadableError'));
                        },
                        onSuccess(stream: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void {
                            resolve(TNSRTCMediaStream.fromNative(stream));
                        },
                    })
                );
            });
        return value.audio ? requestPermissions([android.Manifest.permission.RECORD_AUDIO]).then(start) : start();
    }

    public static enumerateDevices(): Promise<TNSMediaDevicesInfo[]> {
        return new Promise((resolve, reject) => {
            const info = io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.enumerateDevices(Application.android.foregroundActivity || Utils.android.getApplicationContext());
            const size = info.size();
            const devices: TNSMediaDevicesInfo[] = [];
            for (let i = 0; i < size; i++) {
                try {
                    const device = JSON.parse(info.get(i));
                    devices.push(new TNSMediaDevicesInfo(device.deviceId, device.groupId, device.kind, device.label));
                } catch (e) {}
            }
            resolve(devices);
        });
    }
}
