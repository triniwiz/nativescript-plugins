//
//  NSCRTCRtpTransceiver.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCRtpTransceiver)
@objcMembers public class NSCRTCRtpTransceiver: NSObject{
    private var _rtpTransceiver: RTCRtpTransceiver
    weak var connection: RTCPeerConnection?
    
    
    public init(rtpTransceiver: RTCRtpTransceiver) {
        _rtpTransceiver = rtpTransceiver
    }

    @nonobjc init(rtpTransceiver: RTCRtpTransceiver, connection: RTCPeerConnection) {
        _rtpTransceiver = rtpTransceiver
        self.connection = connection
    }
    
    
    public var rtpTransceiver: RTCRtpTransceiver {
        get {
            return _rtpTransceiver
        }
    }
    
    public var direction: NSCRTCRtpTransceiverDirection {
        get{
            return NSCRTCRtpTransceiverDirection.init(direction: _rtpTransceiver.direction)
        }
        set{
            var error: NSError?
            _rtpTransceiver.setDirection(newValue.rtcValue, error: &error)
            if let error = error {
                NSLog("NSCRTCRtpTransceiver: failed to set direction: %@", error.localizedDescription)
            }
        }
    }
    
    
  public var currentDirection: NSCRTCRtpTransceiverDirection {
        get{
            var direction = RTCRtpTransceiverDirection.inactive
            if(!_rtpTransceiver.currentDirection(&direction)){
                return .NONE
            }
            return NSCRTCRtpTransceiverDirection(direction: direction)
        }
    }
    
    public var mid:  String? {
        get{
            // nil before negotiation even though the header declares it nonnull.
            let mid: String? = _rtpTransceiver.mid
            if let mid = mid, !mid.isEmpty {
                return mid
            }
            return nil
        }
    }

    public var kind: String {
        return _rtpTransceiver.mediaType == .video ? "video" : "audio"
    }

    // Returns an error ("<DOMException name>: <message>") or nil.
    public func updateDirection(_ direction: String) -> String? {
        let value: RTCRtpTransceiverDirection
        switch direction {
        case "sendrecv":
            value = .sendRecv
        case "sendonly":
            value = .sendOnly
        case "recvonly":
            value = .recvOnly
        case "inactive":
            value = .inactive
        default:
            return "TypeError: invalid direction '\(direction)'"
        }
        if _rtpTransceiver.isStopped {
            return "InvalidStateError: the transceiver is stopped"
        }
        var error: NSError?
        _rtpTransceiver.setDirection(value, error: &error)
        if let error = error {
            return NSCUtils.domError(error, fallback: "InvalidStateError")
        }
        return nil
    }
    
    public var receiver:  NSCRTCRtpReceiver {
        get{
            let receiver = NSCRTCRtpReceiver(rtpReceiver: _rtpTransceiver.receiver)
            receiver.connection = connection
            return receiver
        }
    }
    
    public var sender: NSCRTCRtpSender {
        get{
            let sender = NSCRTCRtpSender(sender: _rtpTransceiver.sender)
            sender.connection = connection
            return sender
        }
    }

    // Returns "<DOMException name>: <message>" or nil.
    public func updateCodecPreferences(_ codecs: String) -> String? {
        guard let data = codecs.data(using: .utf8),
              let requested = (try? JSONSerialization.jsonObject(with: data)) as? [[String: Any]] else {
            return "TypeError: invalid codec list"
        }
        var preferences: [RTCRtpCodecCapability] = []
        if !requested.isEmpty {
            let kind = _rtpTransceiver.mediaType == .video ? kRTCMediaStreamTrackKindVideo : kRTCMediaStreamTrackKindAudio
            let available = NSCRTCPeerConnection.factory.rtpReceiverCapabilities(forKind: kind).codecs
            let fmtps = available.map { $0.parameters }
            for codec in requested {
                let mimeType = (codec["mimeType"] as? String) ?? ""
                let clockRate = (codec["clockRate"] as? NSNumber)?.intValue
                let channels = (codec["channels"] as? NSNumber)?.intValue
                let fmtp = codec["sdpFmtpLine"] as? String
                let parameters = NSCUtils.fmtpParameters(fmtp)
                let index = available.indices.first { i in
                    let candidate = available[i]
                    return candidate.mimeType.caseInsensitiveCompare(mimeType) == .orderedSame
                        && candidate.clockRate?.intValue == clockRate
                        && candidate.numChannels?.intValue == channels
                        && fmtps[i] == parameters
                }
                guard let match = index else {
                    return "InvalidModificationError: \(mimeType) is not a supported codec"
                }
                preferences.append(available[match])
            }
        }
        do {
            // The deprecated non-throwing overload keeps the error label on the import.
            try _rtpTransceiver.setCodecPreferences(preferences, error: ())
        } catch {
            return NSCUtils.domError(error, fallback: "InvalidModificationError")
        }
        return nil
    }
    
    
    public var stopped:  Bool {
        get{
            return _rtpTransceiver.isStopped
        }
    }
    
    
    public func stop() {
        _rtpTransceiver.stopInternal()
    }
}
