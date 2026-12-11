//
//   NSCRTCRtpParameters.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCRtpParameters)
@objcMembers public class  NSCRTCRtpParameters:NSObject {
    private var _parameters: RTCRtpParameters
    
    public init(parameters: RTCRtpParameters) {
        _parameters = parameters
    }
    
    public var parameters: RTCRtpParameters{
        get {
            return _parameters
        }
    }
}
