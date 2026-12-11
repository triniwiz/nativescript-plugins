//
//  NSCRTCDataChannel.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCDataChannel)
@objcMembers public class NSCRTCDataChannel: NSObject, RTCDataChannelDelegate {
    private var _dataChannel: RTCDataChannel
    private var attached = false
    // Events that arrive before JS calls attach().
    private var pending: [() -> Void] = []

    public var onStateChange: ((String) -> Void)?
    public var onMessage: ((String) -> Void)?
    public var onBinaryMessage: ((Data) -> Void)?
    public var onBufferedAmountChange: ((UInt64, UInt64) -> Void)?

    public init (channel: RTCDataChannel){
        _dataChannel = channel
        super.init()
        channel.delegate = self
    }

    public var dataChannel: RTCDataChannel {
        return _dataChannel
    }

    public var label: String {
        return _dataChannel.label
    }

    public var channelId: Int32 {
        return _dataChannel.channelId
    }

    public var readyState: String {
        return NSCRTCDataChannel.stateName(_dataChannel.readyState)
    }

    public var bufferedAmount: UInt64 {
        return _dataChannel.bufferedAmount
    }

    public func attach() {
        attached = true
        let queued = pending
        pending = []
        queued.forEach { $0() }
    }

    public func sendText(_ text: String) -> Bool {
        return _dataChannel.sendData(RTCDataBuffer(data: Data(text.utf8), isBinary: false))
    }

    public func sendBinary(_ data: Data) -> Bool {
        return _dataChannel.sendData(RTCDataBuffer(data: data, isBinary: true))
    }

    public func close() {
        _dataChannel.close()
    }

    private func post(_ event: @escaping () -> Void) {
        DispatchQueue.main.async {
            if self.attached {
                event()
            } else {
                self.pending.append(event)
            }
        }
    }

    private static func stateName(_ state: RTCDataChannelState) -> String {
        switch state {
        case .connecting:
            return "connecting"
        case .open:
            return "open"
        case .closing:
            return "closing"
        default:
            return "closed"
        }
    }

    public func dataChannelDidChangeState(_ dataChannel: RTCDataChannel) {
        let state = NSCRTCDataChannel.stateName(dataChannel.readyState)
        post { [weak self] in self?.onStateChange?(state) }
    }

    public func dataChannel(_ dataChannel: RTCDataChannel, didReceiveMessageWith buffer: RTCDataBuffer) {
        if buffer.isBinary {
            let data = buffer.data
            post { [weak self] in self?.onBinaryMessage?(data) }
        } else {
            let text = String(data: buffer.data, encoding: .utf8) ?? ""
            post { [weak self] in self?.onMessage?(text) }
        }
    }

    public func dataChannel(_ dataChannel: RTCDataChannel, didChangeBufferedAmount amount: UInt64) {
        let current = dataChannel.bufferedAmount
        post { [weak self] in self?.onBufferedAmountChange?(amount, current) }
    }
}
