# Troubleshooting

## Native classes are undefined after installing a plugin

The native project wasn't regenerated. Run `ns clean` and build again. This also applies after upgrading a plugin whose native dependency changed.

## iOS: CocoaPods or Swift Package errors

- Update the CocoaPods spec repo: `pod repo update`.
- Make sure your deployment target satisfies the plugin's minimum. You can raise it in `App_Resources/iOS/build.xcconfig` (`IPHONEOS_DEPLOYMENT_TARGET = 15.0`) and in `App_Resources/iOS/Podfile` (`platform :ios, '15.0'`).
- Some plugins ship Swift Package Manager dependencies, which need NativeScript CLI 8.5+.

## Android: duplicate classes or minSdk errors

- Raise `minSdkVersion` in `App_Resources/Android/app.gradle` when a plugin's SDK requires it.
- Duplicate-class errors usually mean two plugins bundle the same library at different versions. Pin one version with a `configurations.all { resolutionStrategy { force '…' } }` block in `app.gradle`.

## Permissions are denied silently

Camera, microphone, location and notification permissions need usage strings on iOS (`NSCameraUsageDescription`, `NSMicrophoneUsageDescription`, …) and manifest entries on Android. The plugin pages list exactly which ones each plugin needs.

## Still stuck?

Open an issue on [GitHub](https://github.com/triniwiz/nativescript-plugins/issues) with the plugin name and version, your NativeScript CLI and runtime versions, the platform, and a minimal reproduction.
