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
    static var factory: RTCPeerConnectionFactory {
        get {
            if self._factory == nil {
                let encoderFactory = RTCDefaultVideoEncoderFactory()
                let decoderFactory = RTCDefaultVideoDecoderFactory()
                encoderFactory.preferredCodec = getSupportedVideoEncoder(factory: encoderFactory)
                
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
                    listener(error!.localizedDescription)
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
                    listener(error!.localizedDescription)
                }else{
                    listener(nil)
                }
            }
        }
    }
    
    public var connectionState: NSCRTCPeerConnectionState {
        get {
            return NSCRTCPeerConnectionState(state: connection.connectionState)
        }
    }
    
    
    private var onConnectionStateChangeListener: (() -> Void)?
    
    public func onConnectionStateChange(_ listener : @escaping () -> Void){
        onConnectionStateChangeListener = listener
    }
    
    private var onTrackListener: ((NSCRTCTrackEvent) -> ())?
    
    public func onTrack(_ listener :@escaping (NSCRTCTrackEvent) -> Void){
        onTrackListener = listener
    }
    
    private var onRemoveTrackListener: (()-> Void)?
    
    public func onRemoveTrack(_ listener : @escaping () -> Void) {
        onRemoveTrackListener = listener
    }
    
    private var onRemoveStreamListener:((NSCRTCMediaStream) -> Void)?
    
    public func onRemoveStream(_ listener: @escaping (NSCRTCMediaStream) -> Void) {
        onRemoveStreamListener = listener
    }
    
    
    private var onIceGatheringStateChangeListener:(() -> Void)?
    
    
    public func onIceGatheringStateChange(_ listener:  @escaping () -> Void ) {
        onIceGatheringStateChangeListener = listener
    }
    
    
    private var onAddStreamListener:((NSCRTCMediaStream)->Void)?
    
    public func onAddStream(_ listener : @escaping (NSCRTCMediaStream)-> Void) {
        onAddStreamListener = listener
    }
    
    
    private var onNegotiationNeededListener:(()->Void)?
    
    public func onNegotiationNeeded(_ listener : @escaping ()->Void) {
        onNegotiationNeededListener = listener
    }
    
    private var onSignalingStateChangeListener:(()->Void)?
    
    public func onSignalingStateChange(_ listener :@escaping ()->Void) {
        onSignalingStateChangeListener = listener
    }
    
    private var onIceCandidateListener:((NSCRTCIceCandidate)->Void)?
    
    public func onIceCandidate(_ listener :@escaping (NSCRTCIceCandidate)->Void) {
        onIceCandidateListener = listener
    }
    
    
    private var onDataChannelListener:((NSCRTCDataChannelEvent)->Void)?
    
    public func onDataChannel(_ listener :@escaping (NSCRTCDataChannelEvent)->Void) {
        onDataChannelListener = listener
    }
    
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didStartReceivingOn transceiver:
        RTCRtpTransceiver) {
        DispatchQueue.main.async {
            if(self.onTrackListener != nil){
                self.onTrackListener!(NSCRTCTrackEvent(receiver:NSCRTCRtpReceiver(rtpReceiver:  transceiver.receiver), streams: nil, mediaTrack: (transceiver.receiver.track != nil ? NSCRTCMediaStreamTrack(track: transceiver.receiver.track!): nil), transceiver:NSCRTCRtpTransceiver(rtpTransceiver: transceiver)))
            }
        }
    }
    
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didAdd rtpReceiver: RTCRtpReceiver, streams mediaStreams: [RTCMediaStream]) {
        // Unified Plan reports remote tracks through didStartReceivingOn above.
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange newState: RTCIceConnectionState) {
        DispatchQueue.main.async {
            if(self.onConnectionStateChangeListener != nil){
                self.onConnectionStateChangeListener!()
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange newState: RTCIceGatheringState) {
        DispatchQueue.main.async {
            if(self.onIceGatheringStateChangeListener != nil){
                self.onIceGatheringStateChangeListener!()
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange newState: RTCPeerConnectionState) {
        DispatchQueue.main.async {
            if(self.onConnectionStateChangeListener != nil){
                self.onConnectionStateChangeListener!()
            }
        }
    }
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didChange stateChanged: RTCSignalingState) {
        DispatchQueue.main.async {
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
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didOpen dataChannel: RTCDataChannel) {
        DispatchQueue.main.async {
            if (self.onDataChannelListener != nil) {
                self.onDataChannelListener!(NSCRTCDataChannelEvent(channel: NSCRTCDataChannel(channel: dataChannel)));
            }
        }
    }
    
    
    public func peerConnection(_ peerConnection: RTCPeerConnection, didRemove rtpReceiver: RTCRtpReceiver) {
        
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
        _connection.add(candidate.iceCandidate)
    }
    
    public func addTrack(track: NSCRTCMediaStreamTrack, streamIds: [String]) {
        _connection.add(track.mediaStreamTrack, streamIds: streamIds)
    }
    
    public func close() {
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
        
    }
    
    
    public func createAnswer(mediaConstraints: NSCRTCMediaConstraints, listener: @escaping (NSCRTCSessionDescription?, String?) -> Void) {
        if(!mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveVideo", value: "true")) || !mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveVideo", value: "false"))){
            mediaConstraints.mandatory.append(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveVideo", value: "true"))
        }
        
        if(!mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveAudio", value: "true")) || !mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveAudio", value: "false"))){
            mediaConstraints.mandatory.append(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveAudio", value: "true"))
        }
        
        _connection.answer(for: mediaConstraints.mediaConstraints) { (sdp, error) in
            if(error != nil){
                listener(nil,error?.localizedDescription)
            }else{
                listener(NSCRTCSessionDescription(sdp: sdp!),nil)
            }
        }
    }
    
    
    public func createOffer(mediaConstraints: NSCRTCMediaConstraints, listener: @escaping (NSCRTCSessionDescription?, String?) -> Void) {
        
        
        if(!mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveVideo", value: "true")) || !mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveVideo", value: "false"))){
            mediaConstraints.mandatory.append(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveVideo", value: "true"))
        }
        
        if(!mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveAudio", value: "true")) || !mediaConstraints.mandatory.contains(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveAudio", value: "false"))){
            mediaConstraints.mandatory.append(NSCRTCMediaConstraints.NSCRTCKeyValue(key: "OfferToReceiveAudio", value: "true"))
        }
        _connection.offer(for: mediaConstraints.mediaConstraints) { (sdp, error) in
            if(error != nil){
                listener(nil,error?.localizedDescription)
            }else{
                listener(NSCRTCSessionDescription(sdp: sdp!),nil)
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
                list.append(NSCRTCRtpSender(sender: sender))
            }
            return list
        }
    }
}

