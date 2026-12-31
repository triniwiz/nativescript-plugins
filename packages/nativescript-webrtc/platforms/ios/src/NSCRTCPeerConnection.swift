//
//  NSCRTCPeerConnection.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/19/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCPeerConnection)
@objcMembers public class NSCRTCPeerConnection: NSObject , RTCPeerConnectionDelegate, RTCDataChannelDelegate {
    
    public func dataChannelDidChangeState(_ dataChannel: RTCDataChannel) {
        
    }
    
    public func dataChannel(_ dataChannel: RTCDataChannel, didReceiveMessageWith buffer: RTCDataBuffer) {
        
    }
    
    var _connection: RTCPeerConnection
    var configuration: NSCRTCConfiguration

    private var currentConnectionState = RTCPeerConnectionState.new
    private var currentIceConnectionState = RTCIceConnectionState.new
    private var currentIceGatheringState = RTCIceGatheringState.new
    private var currentSignalingState = RTCSignalingState.stable
    private var isClosed = false
    
    private static func getSupportedVideoDecoder(factory: RTCDefaultVideoDecoderFactory) -> RTCVideoCodecInfo{
        let supportedCodecs: [RTCVideoCodecInfo] = factory.supportedCodecs()
        if supportedCodecs.contains(RTCVideoCodecInfo.init(name: kRTCVp9CodecName)) {
            return RTCVideoCodecInfo.init(name: kRTCVp9CodecName)
        } else if supportedCodecs.contains(RTCVideoCodecInfo.init(name: kRTCH264CodecName)){
            return RTCVideoCodecInfo.init(name: kRTCH264CodecName)
        } else {
            return RTCVideoCodecInfo.init(name: kRTCVp8CodecName)
        }
    }
    
    private static func getSupportedVideoEncoder(factory: RTCDefaultVideoEncoderFactory) -> RTCVideoCodecInfo{
        let supportedCodecs: [RTCVideoCodecInfo] = RTCDefaultVideoEncoderFactory.supportedCodecs()
        if supportedCodecs.contains(RTCVideoCodecInfo.init(name: kRTCVp9CodecName)) {
            return RTCVideoCodecInfo.init(name: kRTCVp9CodecName)
        } else if supportedCodecs.contains(RTCVideoCodecInfo.init(name: kRTCH264CodecName)){
            return RTCVideoCodecInfo.init(name: kRTCH264CodecName)
        } else {
            return RTCVideoCodecInfo.init(name: kRTCVp8CodecName)
        }
    }
    
    private static var _factory: RTCPeerConnectionFactory?
    private static var zeroPlayoutDelay = false

    @objc public static func setZeroPlayoutDelay(_ enabled: Bool) -> Bool {
        zeroPlayoutDelay = enabled
        return _factory == nil
    }

    static var factory: RTCPeerConnectionFactory {
        get {
            if self._factory == nil {
                let encoderFactory = RTCDefaultVideoEncoderFactory()
                let decoderFactory = RTCDefaultVideoDecoderFactory()
                encoderFactory.preferredCodec = getSupportedVideoEncoder(factory: encoderFactory)
                
                if zeroPlayoutDelay {
                    RTCPeerConnectionFactory.configureFieldTrials("WebRTC-ForcePlayoutDelay/min_ms:0,max_ms:0/")
                }
                self._factory = RTCPeerConnectionFactory(
                    encoderFactory: encoderFactory
                    , decoderFactory: decoderFactory)
            }
            
            return self._factory!
        }
    }
    
    public override init() {
        configuration = NSCRTCConfiguration()
        // The default configuration is always valid, so the factory cannot return nil here.
        _connection = NSCRTCPeerConnection.factory.peerConnection(with: configuration.configuration, constraints: RTCMediaConstraints(mandatoryConstraints: nil, optionalConstraints: nil), delegate: nil)!
        super.init()
        _connection.delegate = self
    }
    
    // Returns nil (null in JS) when libwebrtc rejects the configuration.
    public init?(config: NSCRTCConfiguration) {
        configuration = config
        guard let connection = NSCRTCPeerConnection.factory.peerConnection(with: configuration.configuration, constraints: RTCMediaConstraints(mandatoryConstraints: nil, optionalConstraints: nil), delegate: nil) else {
            return nil
        }
        _connection = connection
        super.init()
        _connection.delegate = self
    }
    
    public var localDescription: NSCRTCSessionDescription? {
        get {
            if(connection.localDescription != nil){
                return NSCRTCSessionDescription(sdp: connection.localDescription!)
            }
            return nil
        }
    }
    
    public func localDescription(sdp: NSCRTCSessionDescription, listener: @escaping (String?) -> Void){
        connection.setLocalDescription(sdp.sessionDescription) { (error) in
            DispatchQueue.main.async {
                if(error != nil){
                    listener(NSCUtils.domError(error!))
                }else{
                    listener(nil)
                }
            }
        }
    }
    
    public var remoteDescription: NSCRTCSessionDescription? {
        get {
            if(connection.remoteDescription != nil){
                return NSCRTCSessionDescription(sdp: connection.remoteDescription!)
            }
            return nil
        }
    }
    
    public func remoteDescription(sdp: NSCRTCSessionDescription, listener: @escaping (String?) -> Void){
        _connection.setRemoteDescription(sdp.sessionDescription) { (error) in
            DispatchQueue.main.async {
                if(error != nil){
                    listener(NSCUtils.domError(error!))
                }else{
                    listener(nil)
                }
            }
        }
    }
    
    public var connectionState: NSCRTCPeerConnectionState {
        get {
            return NSCRTCPeerConnectionState(state: currentConnectionState)
        }
    }

    public var iceConnectionState: String {
        switch currentIceConnectionState {
        case .new:
            return "new"
        case .checking:
            return "checking"
        case .connected:
            return "connected"
        case .completed:
            return "completed"
        case .failed:
            return "failed"
        case .disconnected:
            return "disconnected"
        case .closed:
            return "closed"
        default:
            return "new"
        }
    }

    public var iceGatheringState: String {
        switch currentIceGatheringState {
        case .gathering:
            return "gathering"
        case .complete:
            return "complete"
        default:
            return "new"
        }
    }

    public var signalingState: String {
        switch currentSignalingState {
        case .stable:
            return "stable"
        case .haveLocalOffer:
            return "have-local-offer"
        case .haveLocalPrAnswer:
            return "have-local-pranswer"
        case .haveRemoteOffer:
            return "have-remote-offer"
        case .haveRemotePrAnswer:
            return "have-remote-pranswer"
        case .closed:
            return "closed"
        default:
            return "stable"
        }
    }
    
    
    private var onConnectionStateChangeListener: (() -> Void)?

    private var onIceConnectionStateChangeListener: (() -> Void)?

    public func onIceConnectionStateChange(_ listener: (() -> Void)?) {
        onIceConnectionStateChangeListener = listener
    }

    private var announcedStreams = Set<String>()
    
    public func onConnectionStateChange(_ listener: (() -> Void)?) {
        onConnectionStateChangeListener = listener
    }
    
    private var onTrackListener: ((NSCRTCTrackEvent) -> ())?
    
    public func onTrack(_ listener: ((NSCRTCTrackEvent) -> Void)?) {
        onTrackListener = listener
    }
    
    private var onRemoveTrackListener: (()-> Void)?
    
    public func onRemoveTrack(_ listener: (() -> Void)?) {
        onRemoveTrackListener = listener
    }
    
    private var onRemoveStreamListener:((NSCRTCMediaStream) -> Void)?
    
    public func onRemoveStream(_ listener: ((NSCRTCMediaStream) -> Void)?) {
        onRemoveStreamListener = listener
    }
    
    
    private var onIceGatheringStateChangeListener:(() -> Void)?
    
    
    public func onIceGatheringStateChange(_ listener: (() -> Void)?) {
        onIceGatheringStateChangeListener = listener
    }
    
    
    private var onAddStreamListener:((NSCRTCMediaStream)->Void)?
    
    public func onAddStream(_ listener: ((NSCRTCMediaStream)-> Void)?) {
        onAddStreamListener = listener
    }
    
    
    private var onNegotiationNeededListener:(()->Void)?
    
    public func onNegotiationNeeded(_ listener: (()->Void)?) {
        onNegotiationNeededListener = listener
    }
    
    private var onSignalingStateChangeListener:(()->Void)?
    
    public func onSignalingStateChange(_ listener: (()->Void)?) {
        onSignalingStateChangeListener = listener
    }
    
    private var onIceCandidateListener:((NSCRTCIceCandidate)->Void)?
    
    public func onIceCandidate(_ listener: ((NSCRTCIceCandidate)->Void)?) {
        onIceCandidateListener = listener
    }

    private var onIceCandidateErrorListener:((String, Int, String, Int, String)->Void)?

    public func onIceCandidateError(_ listener: ((String, Int, String, Int, String)->Void)?) {
        onIceCandidateErrorListener = listener
    }
    
    
    private var onDataChannelListener:((NSCRTCDataChannelEvent)->Void)?
    
    public func onDataChannel(_ listener: ((NSCRTCDataChannelEvent)->Void)?) {
        onDataChannelListener = listener
    }
    
    
    // Raised here rather than in didStartReceivingOn, which carries no streams.
    public func peerConnection(_ peerConnection: RTCPeerConnection, didAdd rtpReceiver: RTCRtpReceiver, streams mediaStreams: [RTCMediaStream]) {
        DispatchQueue.main.async {
            let unifiedPlan = self.configuration.configuration.sdpSemantics == .unifiedPlan
            let streams = mediaStreams.map { NSCRTCMediaStream(mediaStream: $0) }
            if let listener = self.onTrackListener {
                let receiverId = rtpReceiver.receiverId
                let transceiver = unifiedPlan ? self._connection.transceivers.first(where: { $0.receiver.receiverId == receiverId }) : nil
                listener(NSCRTCTrackEvent(receiver: NSCRTCRtpReceiver(rtpReceiver: rtpReceiver, connection: peerConnection), streams: streams, mediaTrack: NSCRTCMediaStreamTrack.wrap(rtpReceiver.track), transceiver: transceiver.map { NSCRTCRtpTransceiver(rtpTransceiver: $0, connection: peerConnection) }))
            }
            // Unified Plan has no didAdd(stream:); announce each remote stream once.
            if unifiedPlan {
                for stream in streams where !self.announcedStreams.contains(stream.id) {
                    self.announcedStreams.insert(stream.id)
                    self.onAddStreamListener?(stream)
                }
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange newState: RTCIceConnectionState) {
        DispatchQueue.main.async {
            if !self.isClosed { self.currentIceConnectionState = newState }
            self.onIceConnectionStateChangeListener?()
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange newState: RTCIceGatheringState) {
        DispatchQueue.main.async {
            if !self.isClosed { self.currentIceGatheringState = newState }
            if(self.onIceGatheringStateChangeListener != nil){
                self.onIceGatheringStateChangeListener!()
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange newState: RTCPeerConnectionState) {
        DispatchQueue.main.async {
            if !self.isClosed { self.currentConnectionState = newState }
            if(self.onConnectionStateChangeListener != nil){
                self.onConnectionStateChangeListener!()
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange stateChanged: RTCSignalingState) {
        DispatchQueue.main.async {
            if !self.isClosed { self.currentSignalingState = stateChanged }
            if(self.onSignalingStateChangeListener != nil){
                self.onSignalingStateChangeListener!()
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didAdd stream: RTCMediaStream) {
        DispatchQueue.main.async {
            if(self.onAddStreamListener != nil){
                self.onAddStreamListener!(NSCRTCMediaStream(mediaStream: stream))
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didRemove stream: RTCMediaStream) {
        DispatchQueue.main.async {
            if(self.onRemoveStreamListener != nil){
                self.onRemoveStreamListener!(NSCRTCMediaStream(mediaStream: stream))
            }
        }
    }
    
    public func peerConnectionShouldNegotiate(_ peerConnection: RTCPeerConnection) {
        DispatchQueue.main.async {
            if(self.onNegotiationNeededListener != nil){
                self.onNegotiationNeededListener!()
            }
        }
    }
    
    
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didGenerate candidate: RTCIceCandidate) {
        DispatchQueue.main.async {
            if (self.onIceCandidateListener != nil) {
                self.onIceCandidateListener!(NSCRTCIceCandidate(candidate: candidate));
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didRemove candidates: [RTCIceCandidate]) {
        
    }

    public func peerConnection(_ peerConnection: RTCPeerConnection, didFailToGatherIceCandidate event: RTCIceCandidateErrorEvent) {
        let address = event.address
        let port = Int(event.port)
        let url = event.url
        let errorCode = Int(event.errorCode)
        let errorText = event.errorText
        DispatchQueue.main.async {
            self.onIceCandidateErrorListener?(address, port, url, errorCode, errorText)
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didOpen dataChannel: RTCDataChannel) {
        DispatchQueue.main.async {
            if (self.onDataChannelListener != nil) {
                self.onDataChannelListener!(NSCRTCDataChannelEvent(channel: NSCRTCDataChannel(channel: dataChannel)));
            }
        }
    }
    
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didRemove rtpReceiver: RTCRtpReceiver) {
        DispatchQueue.main.async {
            self.onRemoveTrackListener?()
        }
    }
    public var defaultIceServers: Array<NSCRTCIceServer> {
        get{
            var list: Array<NSCRTCIceServer> = []
            let defaultIceServers = [
                "stun:stun.l.google.com:19302",
                "stun:stun1.l.google.com:19302",
                "stun:stun2.l.google.com:19302",
                "stun:stun3.l.google.com:19302",
                "stun:stun4.l.google.com:19302"
            ]
            
            for server in defaultIceServers {
                list.append(NSCRTCIceServer(url: server));
            }
            return list;
        }
    }
    
    public func addIceCandidate(candidate: NSCRTCIceCandidate) {
        _connection.add(candidate.iceCandidate) { _ in }
    }

    public func addIceCandidate(candidate: NSCRTCIceCandidate, listener: @escaping (String?) -> Void) {
        _connection.add(candidate.iceCandidate) { (error) in
            DispatchQueue.main.async {
                if let error = error {
                    listener(NSCUtils.domError(error))
                } else {
                    listener(nil)
                }
            }
        }
    }
    
    public func addTrack(track: NSCRTCMediaStreamTrack, streamIds: [String]) -> NSCRTCRtpSender? {
        guard let sender = _connection.add(track.mediaStreamTrack, streamIds: streamIds) else {
            return nil
        }
        return NSCRTCRtpSender(sender: sender, connection: _connection)
    }

    public func removeTrack(sender: NSCRTCRtpSender) -> Bool {
        return _connection.removeTrack(sender.sender)
    }

    private static func transceiverInit(direction: String?, streamIds: [String]?) -> RTCRtpTransceiverInit {
        let config = RTCRtpTransceiverInit()
        switch direction {
        case "sendonly":
            config.direction = .sendOnly
        case "recvonly":
            config.direction = .recvOnly
        case "inactive":
            config.direction = .inactive
        default:
            config.direction = .sendRecv
        }
        if let streamIds = streamIds {
            config.streamIds = streamIds
        }
        return config
    }

    public func addTransceiver(track: NSCRTCMediaStreamTrack, direction: String?, streamIds: [String]?) -> NSCRTCRtpTransceiver? {
        let config = NSCRTCPeerConnection.transceiverInit(direction: direction, streamIds: streamIds)
        guard let transceiver = _connection.addTransceiver(with: track.mediaStreamTrack, init: config) else {
            return nil
        }
        return NSCRTCRtpTransceiver(rtpTransceiver: transceiver, connection: _connection)
    }

    public func addTransceiver(kind: String, direction: String?, streamIds: [String]?) -> NSCRTCRtpTransceiver? {
        let type: RTCRtpMediaType
        switch kind {
        case "audio":
            type = .audio
        case "video":
            type = .video
        default:
            return nil
        }
        let config = NSCRTCPeerConnection.transceiverInit(direction: direction, streamIds: streamIds)
        guard let transceiver = _connection.addTransceiver(of: type, init: config) else {
            return nil
        }
        return NSCRTCRtpTransceiver(rtpTransceiver: transceiver, connection: _connection)
    }

    public func getStats(listener: @escaping (String) -> Void) {
        _connection.statistics(completionHandler: NSCUtils.statsListener(listener))
    }

    public func restartIce() {
        _connection.restartIce()
    }

    public func setConfiguration(config: NSCRTCConfiguration) -> Bool {
        if _connection.setConfiguration(config.configuration) {
            configuration = config
            return true
        }
        return false
    }
    
    public func close() {
        isClosed = true
        currentConnectionState = .closed
        currentIceConnectionState = .closed
        currentSignalingState = .closed
        _connection.close()
    }
    
    
    public func createDataChannel(label: String, channelInit: NSCRTCDataChannelInit) -> NSCRTCDataChannel? {
        let channel = _connection.dataChannel(forLabel: label, configuration: channelInit.channelInit)
        if(channel != nil){
            return NSCRTCDataChannel(channel: channel!)
        }
        return nil
    }
    
    public func dispose() {
        onConnectionStateChangeListener = nil
        onIceConnectionStateChangeListener = nil
        onTrackListener = nil
        onRemoveTrackListener = nil
        onRemoveStreamListener = nil
        onIceGatheringStateChangeListener = nil
        onAddStreamListener = nil
        onNegotiationNeededListener = nil
        onSignalingStateChangeListener = nil
        onIceCandidateListener = nil
        onIceCandidateErrorListener = nil
        onDataChannelListener = nil
    }
    
    
    // nil constraints add nothing (W3C defaults); otherwise OfferToReceive* default to true.
    private static func offerAnswerConstraints(_ mediaConstraints: NSCRTCMediaConstraints?) -> RTCMediaConstraints {
        guard let mediaConstraints = mediaConstraints else {
            return RTCMediaConstraints(mandatoryConstraints: nil, optionalConstraints: nil)
        }
        let isSet = { (key: String) -> Bool in
            mediaConstraints.mandatory.contains(where: { $0.key == key }) || mediaConstraints.optional.contains(where: { $0.key == key })
        }
        if(!isSet("OfferToReceiveVideo")){
            mediaConstraints.mandatory.append(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveVideo", value: "true"))
        }
        
        if(!isSet("OfferToReceiveAudio")){
            mediaConstraints.mandatory.append(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveAudio", value: "true"))
        }
        return mediaConstraints.mediaConstraints
    }
    
    public func createAnswer(mediaConstraints: NSCRTCMediaConstraints?, listener: @escaping (NSCRTCSessionDescription?, String?) -> Void) {
        _connection.answer(for: NSCRTCPeerConnection.offerAnswerConstraints(mediaConstraints)) { (sdp, error) in
            // libwebrtc calls this on its signaling thread: running JS there deadlocks against a
            // synchronous call (e.g. addIceCandidate) the main thread makes into that thread.
            DispatchQueue.main.async {
                if let sdp = sdp, error == nil {
                    listener(NSCRTCSessionDescription(sdp: sdp),nil)
                }else{
                    listener(nil, error.map { NSCUtils.domError($0) } ?? "OperationError: createAnswer failed")
                }
            }
        }
    }
    
    
    public func createOffer(mediaConstraints: NSCRTCMediaConstraints?, listener: @escaping (NSCRTCSessionDescription?, String?) -> Void) {
        _connection.offer(for: NSCRTCPeerConnection.offerAnswerConstraints(mediaConstraints)) { (sdp, error) in
            DispatchQueue.main.async {
                if let sdp = sdp, error == nil {
                    listener(NSCRTCSessionDescription(sdp: sdp),nil)
                }else{
                    listener(nil, error.map { NSCUtils.domError($0) } ?? "OperationError: createOffer failed")
                }
            }
        }
    }
    
    public var connection: RTCPeerConnection {
        get {
            return _connection
        }
    }
    
    public var senders: Array<NSCRTCRtpSender> {
        get {
            var list: [NSCRTCRtpSender] = []
            for sender in _connection.senders {
                list.append(NSCRTCRtpSender(sender: sender, connection: _connection))
            }
            return list
        }
    }

    public var receivers: Array<NSCRTCRtpReceiver> {
        return _connection.receivers.map { NSCRTCRtpReceiver(rtpReceiver: $0, connection: _connection) }
    }

    // libwebrtc aborts if transceivers are read under Plan B.
    public var transceivers: Array<NSCRTCRtpTransceiver> {
        if configuration.configuration.sdpSemantics != .unifiedPlan {
            return []
        }
        return _connection.transceivers.map { NSCRTCRtpTransceiver(rtpTransceiver: $0, connection: _connection) }
    }
}

