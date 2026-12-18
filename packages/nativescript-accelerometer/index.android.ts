import { Utils } from '@nativescript/core';
import { AccelerometerOptions, AccelerometerData, SensorDelay, stopButNotStarted } from './common';

export { SensorDelay };
declare const io;
let accelerometer;
let dataView: Float32Array;

// Matches AccelerometerSensorDelay.fromInt on the native side.
function getNativeDelay(options?: AccelerometerOptions): number {
	if (!options || !options.sensorDelay) {
		return 0;
	}

	switch (options.sensorDelay) {
		case SensorDelay.Normal:
			return 0;
		case SensorDelay.Game:
			return 1;
		case SensorDelay.UI:
			return 2;
		case SensorDelay.Fastest:
			return 3;
		default:
			return 0;
	}
}

export function startAccelerometerUpdates(callback: (data: AccelerometerData) => void, options?: AccelerometerOptions) {
	if (!accelerometer) {
		accelerometer = new io.github.triniwiz.plugins.accelerometer.Accelerometer(Utils.android.getApplicationContext());
		const buffer = accelerometer.getData() as java.nio.ByteBuffer;
		buffer.order(java.nio.ByteOrder.nativeOrder());
		dataView = new Float32Array((<any>ArrayBuffer).from(buffer));
	}
	accelerometer.setSensorDelay(getNativeDelay(options));

	const wrappedCallback = zonedCallback(callback);
	accelerometer.setCallback(
		new io.github.triniwiz.plugins.accelerometer.Accelerometer.Callback({
			onData() {
				wrappedCallback({
					x: dataView[0],
					y: dataView[1],
					z: dataView[2],
				});
			},
		})
	);
	accelerometer.startAccelerometerUpdates();
}

function nativeIsListening(): boolean {
	if (!accelerometer) {
		return false;
	}
	const value = accelerometer.isListening;
	return typeof value === 'function' ? accelerometer.isListening() : !!value;
}

export function stopAccelerometerUpdates() {
	if (nativeIsListening()) {
		accelerometer.stopAccelerometerUpdates();
	} else {
		console.log(stopButNotStarted);
	}
}

export function isListening(): boolean {
	return nativeIsListening();
}
