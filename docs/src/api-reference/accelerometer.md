---
title: Accelerometer
description: Stream accelerometer readings from Core Motion on iOS and SensorManager on Android.
---

# Accelerometer

<PluginHeader />

Streams raw accelerometer readings, including gravity. On iOS it uses `CMMotionManager` from Core Motion; on Android it uses `SensorManager` with `Sensor.TYPE_ACCELEROMETER`. Both platforms report values in g (1 g = 9.81 m/s²) with the same sign convention, so a device lying flat on its back reads roughly `{ x: 0, y: 0, z: -1 }`.

## Installation

```bash
npm install @triniwiz/nativescript-accelerometer
```

No platform setup is required. Raw accelerometer access needs no permission or `Info.plist` usage description on either platform.

## Usage

```ts
import { startAccelerometerUpdates, stopAccelerometerUpdates, isListening, SensorDelay } from '@triniwiz/nativescript-accelerometer';

startAccelerometerUpdates(
  (data) => {
    console.log(`x: ${data.x.toFixed(3)} y: ${data.y.toFixed(3)} z: ${data.z.toFixed(3)}`);
  },
  { sensorDelay: SensorDelay.UI }
);

if (isListening()) {
  stopAccelerometerUpdates();
}
```

Only one listener is active at a time. Calling `startAccelerometerUpdates` while already listening stops the current listener and replaces it with the new callback. The callback always runs on the main thread, inside the zone that was active when you called `startAccelerometerUpdates`, so Angular change detection picks up the updates.

Stop updates when the page or component goes away. The sensor keeps running until you do.

## API

### Functions

| Function | Returns | Description |
| --- | --- | --- |
| `startAccelerometerUpdates(callback: (data: AccelerometerData) => void, options?: AccelerometerOptions)` | `void` | Starts delivering readings to `callback`. Replaces any active listener. On iOS, throws `Accelerometer not available.` if the device has no accelerometer. |
| `stopAccelerometerUpdates()` | `void` | Stops delivering readings. |
| `isListening()` | `boolean` | Whether updates are currently being delivered. |

### AccelerometerData

| Property | Type | Description |
| --- | --- | --- |
| `x` | `number` | Acceleration along the X axis, in g. |
| `y` | `number` | Acceleration along the Y axis, in g. |
| `z` | `number` | Acceleration along the Z axis, in g. |

### AccelerometerOptions

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `sensorDelay` | `SensorDelay \| 'normal' \| 'ui' \| 'game' \| 'fastest'` | `SensorDelay.Normal` | How often readings are delivered. |

### SensorDelay

String enum. The plain string values (`'normal'`, `'ui'`, `'game'`, `'fastest'`) are also accepted.

| Member | Value | iOS update interval | Android rate |
| --- | --- | --- | --- |
| `Normal` | `'normal'` | 0.2 s | `SENSOR_DELAY_NORMAL` |
| `UI` | `'ui'` | 0.06 s | `SENSOR_DELAY_UI` |
| `Game` | `'game'` | 0.02 s | `SENSOR_DELAY_GAME` |
| `Fastest` | `'fastest'` | 0.001 s | `SENSOR_DELAY_FASTEST` |

Android treats the rate as a hint; the system may deliver events faster or slower.

## Platform notes

- **iOS**: The iOS Simulator has no accelerometer. `startAccelerometerUpdates` throws there, so test on a device.
- **Android**: The emulator provides a virtual accelerometer you can drive from the extended controls. If the device has no accelerometer, `startAccelerometerUpdates` does not throw; the callback is simply never called.
- Calling `stopAccelerometerUpdates` when not listening logs a message and does nothing.
