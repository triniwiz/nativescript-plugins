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
        if (constraints.facingMode != nil) {
            let facingMode = constraints.facingMode;
            let useFrontCamera = facingMode == nil || !facingMode!.elementsEqual("environment")
            let capturer = NSCRTCMediaDevices.videoTrackcapturerMap[_videoTrack.trackId]
            if (capturer != nil) {
                if (!capturer!.position.elementsEqual(constraints.facingMode!)) {
                    if (capturer?.capturer != nil) {
                        
                        let devices = RTCCameraVideoCapturer.captureDevices()
                        var selectedDevice: AVCaptureDevice?
                        let pos = useFrontCamera
                            ? AVCaptureDevice.Position.front
                            : AVCaptureDevice.Position.back
                        for device in devices {
                            if(device.position == pos){
                                selectedDevice = device
                                break
                            }
                        }
                        
                        let w = capturer!.width
                        let h = capturer!.height
                        
                        let format = NSCRTCMediaDevices.selectFormatForDevice(device: selectedDevice!, width: Int32(w), height: Int32(h), capturer: capturer!.capturer!)
                        let fps = NSCRTCMediaDevices.selectFpsForFormat(format: format)
                        
                        capturer?.capturer!.startCapture(with: selectedDevice!, format: format, fps: Int(fps)) { (e: Error?) in
                            if(e != nil){
                                DispatchQueue.main.async {
                                    listener(e!.localizedDescription)
                                }
                            }else{
                                capturer?.position = useFrontCamera ? "user":"environment"
                                NSCRTCMediaDevices.videoTrackcapturerMap[self._videoTrack.trackId] = capturer
                                DispatchQueue.main.async {
                                    listener(nil)
                                }
                            }
                        }
                        
                        
                    }
                }
                
            }
        }
        
    }
}
