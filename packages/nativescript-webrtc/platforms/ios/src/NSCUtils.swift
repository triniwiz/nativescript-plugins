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

    // "<DOMException name>: <message>", parsed back into Error.name on the JS side.
    // RTCPeerConnectionErrorDomain carries webrtc::RTCErrorType as the code where libwebrtc provides one.
    static func domError(_ error: Error, fallback: String = "OperationError") -> String {
        let nsError = error as NSError
        let message = nsError.localizedDescription
        var name = fallback
        if nsError.domain.hasSuffix("RTCPeerConnectionErrorDomain") || nsError.domain.hasSuffix("RTCRtpTransceiverErrorDomain") {
            switch nsError.code {
            case 6:
                name = "InvalidStateError"
            case 7:
                name = "InvalidModificationError"
            default:
                break
            }
        }
        if name == fallback {
            let lower = message.lowercased()
            if lower.contains("wrong state") || lower.contains("closed") || lower.contains("shut down") {
                name = "InvalidStateError"
            }
        }
        return "\(name): \(message)"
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
