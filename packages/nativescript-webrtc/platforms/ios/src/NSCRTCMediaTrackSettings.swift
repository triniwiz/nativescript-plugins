//
//  NSCRTCMediaTrackSettings.swift
//  WebRTC
//
//  Created by Osei Fortune on 5/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation

@objc(NSCRTCMediaTrackSettings)
@objcMembers public class NSCRTCMediaTrackSettings: NSObject {
    var id: String
    var type: String
    public init(id: String, type: String) {
        self.id = id
        self.type = type
    }
    
    private var capture: NSCRTCMediaDevices.NSCCapturer? {
        get {
            return NSCRTCMediaDevices.videoTrackcapturerMap[id]
        }
    }
    
    private var isVideo: Bool {
        return type.elementsEqual("video")
    }
    
    public var width: Int {
        get{
            if isVideo && capture != nil {
                return capture!.width
            }
            return 0
        }
    }
    
    public var height: Int{
        get{
            if isVideo && capture != nil {
                return capture!.height
            }
            return 0
        }
    }
    
    public var frameRate: Int {
        get{
            if isVideo && capture != nil {
                return capture!.frameRate
            }
            return 0
        }
    }
    
    public var aspectRatio: Double {
        get {
            if isVideo && capture != nil {
                return capture!.aspectRatio
            }
            return 0
        }
    }
    
    public var deviceId: String {
        if isVideo, let capture = capture {
            return capture.deviceId
        }
        return ""
    }

    public var facingMode: String {
        get {
            if isVideo && capture != nil {
                return capture!.position
            }
            return ""
        }
    }
}
