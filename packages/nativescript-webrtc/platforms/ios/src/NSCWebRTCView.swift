//
//  NSCWebRTCView.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/19/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCWebRTCView)
@objcMembers public class NSCWebRTCView: UIView, RTCVideoViewDelegate{
    
    public func videoView(_ videoView: RTCVideoRenderer, didChangeVideoSize size: CGSize) {
        
    }
    
    private let videoView = NSCVideoLayerView(frame: .zero)
    private var mirror: Bool = false
    private var track: RTCVideoTrack?
    private var mediaStream: NSCRTCMediaStream?
    
    public convenience init(){
        self.init(frame: .zero)
    }
    
    public override init(frame: CGRect) {
        super.init(frame: frame)
        setupView()
    }
    
    public required init?(coder aDecoder: NSCoder) {
        super.init(coder: aDecoder)
        setupView()
    }
    
    private func setupView(){
        self.videoView.delegate = self
        self.videoView.frame = self.bounds
        self.addSubview(self.videoView)
    }
    
    public func setSize(size: CGSize){
        self.videoView.setSize(size)
    }
    
    @objc(NSCWebRTCViewScaling)
    public enum Scaling: Int {
        case fit
        case fill
        case none
    }
    
    
    public func setScaling(scale: Scaling){
        switch scale {
        case .fill:
            self.contentMode = .scaleAspectFill
            self.videoView.videoGravity = .resizeAspectFill
        case .fit:
            self.contentMode = .scaleAspectFit
            self.videoView.videoGravity = .resizeAspect
        default:
            self.contentMode = .scaleToFill
            self.videoView.videoGravity = .resize
        }
    }
    
    public override func layoutSubviews() {
        self.videoView.frame = self.bounds
    }
    
    public func setMirror(mirror: Bool){
        self.mirror = mirror
        self.transform = mirror ? CGAffineTransform(scaleX: -1.0, y: 1.0) : .identity
    }
    
    public func setVideoTrack(track: RTCVideoTrack?){
        if let current = self.track {
            current.remove(self.videoView)
        }
        self.track = track
        if let track = track {
            self.videoView.resume()
            track.add(self.videoView)
        }
    }

    public func clearSrcObject() {
        setVideoTrack(track: nil)
        self.mediaStream = nil
        self.videoView.clear()
    }
    
    private func setupStream(){
        if let track = mediaStream?.videoTracks.first {
            setVideoTrack(track: track.videoTrack)
        }
    }
    
    public func setSrcObject(stream: NSCRTCMediaStream) {
        mediaStream = stream
        setupStream()
    }
    
    public func setSrcObject(with rtcStream: RTCMediaStream) {
        mediaStream = NSCRTCMediaStream(mediaStream: rtcStream)
        setupStream()
        
    }
    
    public func setSrcObject(withTrack rtcStreamTrack: NSCRTCMediaStreamTrack) {
        setSrcObject(withRtc: rtcStreamTrack.mediaStreamTrack)
    }
    
    public func setSrcObject(withRtc mediaStreamTrack: RTCMediaStreamTrack) {
        if let track = mediaStreamTrack as? RTCVideoTrack {
            setVideoTrack(track: track)
        }
    }
}
