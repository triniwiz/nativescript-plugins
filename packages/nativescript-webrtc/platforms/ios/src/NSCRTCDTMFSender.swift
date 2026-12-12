    //
    //  NSCRTCDTMFSender.swift
    //  NSCWebRTC
    //
    //  Created by Osei Fortune on 1/23/19.
    //  Copyright © 2019 Osei Fortune. All rights reserved.
    //
    
    import Foundation
    import WebRTC
    
    @objc(NSCRTCDTMFSender)
    @objcMembers public class NSCRTCDTMFSender: NSObject {
        private var _sender: RTCDtmfSender
        
        public init(sender: RTCDtmfSender) {
            _sender = sender;
        }
        
        public var toneBuffer: String {
            get{
                return _sender.remainingTones()
            }
        }
        
        public var sender: RTCDtmfSender {
            get {
                return _sender
            }
        }
        
        public func dispose() {
            
        }
        
        public var canInsertDTMF: Bool {
            return _sender.canInsertDtmf
        }

        // duration and interToneGap are in milliseconds, as in the W3C API.
        @objc public func insertDTMF(tones: String, duration: Double, interToneGap: Double) -> Bool {
            return _sender.insertDtmf(tones, duration: duration / 1000, interToneGap: interToneGap / 1000)
        }
    }
