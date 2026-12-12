//
//  NSCVideoTrack.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCVideoTrack)
@objcMembers public class NSCRTCVideoTrack: NSCRTCMediaStreamTrack {
    private var _videoTrack: RTCVideoTrack
    
    public init(_ track: RTCVideoTrack) {
        _videoTrack = track
        super.init(track: track)
    }
    
    public var videoTrack: RTCVideoTrack {
        get{
            return _videoTrack
        }
    }
    
    public func applyConstraints(constraints: NSCRTCMediaTrackConstraints, listener: @escaping (_ error : String?) -> ()) {
        guard let facingMode = constraints.facingMode,
              let capturer = NSCRTCMediaDevices.videoTrackcapturerMap[_videoTrack.trackId],
              let cameraCapturer = capturer.capturer,
              capturer.position != facingMode else {
            listener(nil)
            return
        }
        let useFrontCamera = facingMode != "environment"
        let pos = useFrontCamera ? AVCaptureDevice.Position.front : AVCaptureDevice.Position.back
        guard let selectedDevice = RTCCameraVideoCapturer.captureDevices().first(where: { $0.position == pos }) else {
            listener("OverconstrainedError: no camera matches facingMode")
            return
        }
        guard let format = NSCRTCMediaDevices.selectFormat(device: selectedDevice, width: capturer.width, height: capturer.height, frameRate: capturer.frameRate, capturer: cameraCapturer) else {
            listener("NotReadableError: the camera has no usable capture format")
            return
        }
        let fps = NSCRTCMediaDevices.selectFps(format: format, frameRate: capturer.frameRate)
        cameraCapturer.startCapture(with: selectedDevice, format: format, fps: fps) { (e: Error?) in
            DispatchQueue.main.async {
                if let e = e {
                    listener("NotReadableError: \(e.localizedDescription)")
                } else {
                    capturer.position = useFrontCamera ? "user" : "environment"
                    capturer.deviceId = selectedDevice.uniqueID
                    for (id, entry) in NSCRTCMediaDevices.videoTrackcapturerMap where entry === capturer {
                        NSCRTCMediaStreamTrack.labels[id] = selectedDevice.localizedName
                    }
                    listener(nil)
                }
            }
        }
    }
}
