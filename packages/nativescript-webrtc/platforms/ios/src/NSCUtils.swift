//
//  NSCUtils.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import AVFoundation

@objc(NSCUtils)
@objcMembers public class NSCUtils: NSObject {
    public static func getUUID() -> String {
    return UUID().uuidString
    }
    
    public static func getLongUUID() -> Int64 {
        return 0
    }
}

@objc(NSCAVCaptureState)
@objcMembers public class NSCAVCaptureState: NSObject {
    private static func isDenied(_ type: AVMediaType) -> Bool {
        let status = AVCaptureDevice.authorizationStatus(for: type)
        return status == .denied || status == .restricted
    }

    public static func isVideoDisabled() -> Bool {
        return isDenied(.video)
    }

    public static func isAudioDisabled() -> Bool {
        return isDenied(.audio)
    }
}
