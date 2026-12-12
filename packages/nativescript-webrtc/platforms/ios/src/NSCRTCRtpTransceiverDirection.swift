//
//  NSCRTCRtpTransceiverDirection.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCRtpTransceiverDirection)
public enum NSCRTCRtpTransceiverDirection: Int, RawRepresentable {
    case INACTIVE
    case RECV_ONLY
    case SEND_ONLY
    case SEND_RECV
    case NONE
    case STOPPED
    
    public typealias RawValue = String
    public var rawValue: RawValue {
        switch self {
        case .INACTIVE:
            return "inactive"
        case .RECV_ONLY:
            return "recvonly"
        case .SEND_ONLY:
            return "sendonly"
        case .SEND_RECV:
            return "sendrecv"
        case .NONE:
            return ""
        case .STOPPED:
            return "stopped"
        }
    }
    
    public init(rawValue: RawValue) {
        switch rawValue {
        case "inactive":
            self = .INACTIVE
        case "recvonly":
            self = .RECV_ONLY
        case "sendonly":
            self = .SEND_ONLY
        case "sendrecv":
            self = .SEND_RECV
        case "stopped":
            self = .STOPPED
        default:
            self = .INACTIVE
        }
    }
    
    public init(direction: RTCRtpTransceiverDirection) {
        switch direction {
        case .inactive:
            self = .INACTIVE
        case .recvOnly:
            self = .RECV_ONLY
        case .sendOnly:
            self = .SEND_ONLY
        case .sendRecv:
            self = .SEND_RECV
        case .stopped:
            self = .STOPPED
        default:
            self = .INACTIVE
        }
    }
    
    public var rtcValue: RTCRtpTransceiverDirection{
        switch self {
        case .INACTIVE:
            return RTCRtpTransceiverDirection.inactive
        case .RECV_ONLY:
            return RTCRtpTransceiverDirection.recvOnly
        case .SEND_ONLY:
            return RTCRtpTransceiverDirection.sendOnly
        case .SEND_RECV:
            return RTCRtpTransceiverDirection.sendRecv
        case .NONE:
            return RTCRtpTransceiverDirection.inactive
        case .STOPPED:
            return RTCRtpTransceiverDirection.stopped
        }
    }
}
