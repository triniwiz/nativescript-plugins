//
//  NSCRTCDataChannelInit.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCDataChannelInit)
@objcMembers public class NSCRTCDataChannelInit: NSObject {
    // The SDK's maxPacketLifeTime/maxRetransmits getters abort when unset, so they are tracked here and only ever written.
    public let channelInit = RTCDataChannelConfiguration()

    public var id: Int32 {
        get { channelInit.channelId }
        set { channelInit.channelId = newValue }
    }

    public var ordered: Bool {
        get { channelInit.isOrdered }
        set { channelInit.isOrdered = newValue }
    }

    public var negotiated: Bool {
        get { channelInit.isNegotiated }
        set { channelInit.isNegotiated = newValue }
    }

    public var `protocol`: String {
        get { channelInit.protocol }
        set { channelInit.protocol = newValue }
    }

    /// -1 when unset.
    public var maxPacketLifeTime: Int32 = -1 {
        didSet {
            if maxPacketLifeTime >= 0 { channelInit.maxPacketLifeTime = maxPacketLifeTime }
        }
    }

    /// -1 when unset.
    public var maxRetransmits: Int32 = -1 {
        didSet {
            if maxRetransmits >= 0 { channelInit.maxRetransmits = maxRetransmits }
        }
    }
}
