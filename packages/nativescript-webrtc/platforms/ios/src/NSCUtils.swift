//
//  NSCUtils.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import AVFoundation
import WebRTC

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

    // NaN/Infinity members are dropped: JSONSerialization raises on them.
    static func statsJSON(_ report: RTCStatisticsReport) -> String {
        var entries: [[String: Any]] = []
        entries.reserveCapacity(report.statistics.count)
        for stats in report.statistics.values {
            var entry: [String: Any] = [:]
            entry.reserveCapacity(stats.values.count + 3)
            for (key, value) in stats.values {
                if let value = jsonValue(value) {
                    entry[key] = value
                }
            }
            entry["id"] = stats.id
            entry["type"] = stats.type
            entry["timestamp"] = stats.timestamp_us / 1000
            entries.append(entry)
        }
        guard let data = try? JSONSerialization.data(withJSONObject: entries), let json = String(data: data, encoding: .utf8) else {
            return "[]"
        }
        return json
    }

    private static func jsonValue(_ value: Any) -> Any? {
        if let number = value as? NSNumber {
            if CFNumberIsFloatType(number) && !number.doubleValue.isFinite {
                return nil
            }
            return number
        }
        if value is NSString {
            return value
        }
        if let list = value as? [Any] {
            return list.compactMap { jsonValue($0) }
        }
        if let map = value as? [String: Any] {
            return map.compactMapValues { jsonValue($0) }
        }
        return nil
    }

    static func statsListener(_ listener: @escaping (String) -> Void) -> (RTCStatisticsReport) -> Void {
        return { report in
            let json = statsJSON(report)
            DispatchQueue.main.async {
                listener(json)
            }
        }
    }

    // Sorted keys, matching libwebrtc's std::map ordering.
    static func fmtpLine(_ parameters: [String: String]) -> String? {
        if parameters.isEmpty {
            return nil
        }
        return parameters.keys.sorted().map { key in
            let value = parameters[key] ?? ""
            return value.isEmpty ? key : "\(key)=\(value)"
        }.joined(separator: ";")
    }

    static func fmtpParameters(_ line: String?) -> [String: String] {
        var parameters: [String: String] = [:]
        guard let line = line else {
            return parameters
        }
        for part in line.split(separator: ";") {
            let pair = part.split(separator: "=", maxSplits: 1)
            let key = pair[0].trimmingCharacters(in: .whitespaces)
            if key.isEmpty {
                continue
            }
            parameters[key] = pair.count > 1 ? pair[1].trimmingCharacters(in: .whitespaces) : ""
        }
        return parameters
    }

    static func codecJSON(_ codec: RTCRtpCodecCapability) -> [String: Any] {
        var json: [String: Any] = ["mimeType": codec.mimeType]
        if let clockRate = codec.clockRate {
            json["clockRate"] = clockRate
        }
        if let channels = codec.numChannels {
            json["channels"] = channels
        }
        if let fmtp = fmtpLine(codec.parameters) {
            json["sdpFmtpLine"] = fmtp
        }
        return json
    }

    static func capabilitiesJSON(_ capabilities: RTCRtpCapabilities) -> String? {
        let json: [String: Any] = [
            "codecs": capabilities.codecs.map { codecJSON($0) },
            "headerExtensions": capabilities.headerExtensions.map { ["uri": $0.uri] }
        ]
        guard let data = try? JSONSerialization.data(withJSONObject: json) else {
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    static func mediaKind(_ kind: String) -> String? {
        switch kind {
        case "audio":
            return kRTCMediaStreamTrackKindAudio
        case "video":
            return kRTCMediaStreamTrackKindVideo
        default:
            return nil
        }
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
