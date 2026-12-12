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
    
    private var videoView: RTCMTLVideoView?
    private var mirror: Bool = false
    private var track: RTCVideoTrack?
    private var mediaStream: NSCRTCMediaStream?
    
    public convenience init(){
        self.init(frame: .zero)
        self.videoView = RTCMTLVideoView(frame: frame)
        if(self.videoView != nil){
            self.videoView!.delegate = self
            self.videoView!.frame = self.bounds
            self.addSubview(videoView!)
        }
    }
    
    public override init(frame: CGRect) {
        super.init(frame: frame)
        self.videoView = RTCMTLVideoView(frame: frame)
        if(self.videoView != nil){
            self.videoView!.delegate = self
            self.videoView!.frame = self.bounds
            self.videoView?.setSize(self.bounds.size)
            self.addSubview(videoView!)
        }
    }
    
    public func setSize(size: CGSize){
        self.videoView?.setSize(size)
    }
    
    public required init?(coder aDecoder: NSCoder) {
        super.init(coder: aDecoder)
        self.videoView = RTCMTLVideoView(frame: self.bounds)
        if(self.videoView != nil){
            self.videoView!.delegate = self
            self.videoView!.frame = self.bounds
            self.addSubview(videoView!)
        }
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
            self.videoView?.videoContentMode = .scaleAspectFill
        case .fit:
            self.contentMode = .scaleAspectFit
            self.videoView?.videoContentMode = .scaleAspectFit
        default:
            self.contentMode = .scaleToFill
            self.videoView?.videoContentMode = .scaleToFill
        }
        self.videoView?.setNeedsLayout()
        self.setNeedsLayout()
    }
    
    public override func layoutSubviews() {
        if(self.videoView != nil){
            self.videoView!.frame = self.bounds
        }
    }
    
    public func setMirror(mirror: Bool){
        self.mirror = mirror
        self.transform = mirror ? CGAffineTransform(scaleX: -1.0, y: 1.0) : .identity
    }
    
    private func setupTrack(){
        if (track != nil && self.videoView != nil) {
            track!.add(self.videoView!)
        }
    }
    
    public func setVideoTrack(track: RTCVideoTrack?){
        if let current = self.track, let videoView = self.videoView {
            current.remove(videoView)
        }
        self.track = track
        self.setupTrack()
    }

    public func clearSrcObject() {
        if let current = self.track, let videoView = self.videoView {
            current.remove(videoView)
        }
        self.track = nil
        self.mediaStream = nil
        // RTCMTLVideoView keeps showing its last frame, so swap in a fresh one.
        guard let old = self.videoView else {
            return
        }
        let fresh = RTCMTLVideoView(frame: self.bounds)
        fresh.delegate = self
        fresh.videoContentMode = old.videoContentMode
        old.removeFromSuperview()
        self.videoView = fresh
        self.addSubview(fresh)
    }
    
    
    private func setupStream(){
        if (mediaStream != nil && mediaStream!.videoTracks.count > 0) {
            let track = mediaStream!.videoTracks.first
            if (self.track != nil) {
                if(self.videoView != nil){
                    self.track?.remove(self.videoView!)
                }
                self.track = nil
            }
            self.track = track?.videoTrack
            if(self.track != nil && self.videoView != nil){
                self.track?.add(self.videoView!)
            }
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
        if(rtcStreamTrack.mediaStreamTrack is RTCVideoTrack) {
            if (self.track != nil) {
                if(self.videoView != nil){
                    self.track?.remove(self.videoView!)
                }
                self.track = nil
            }
            self.track = rtcStreamTrack.mediaStreamTrack as? RTCVideoTrack
            if(self.track != nil && self.videoView != nil){
                self.track?.add(self.videoView!)
            }
        }
    }
    
    
    public func setSrcObject(withRtc mediaStreamTrack: RTCMediaStreamTrack) {
        if(mediaStreamTrack is RTCVideoTrack) {
            if (self.track != nil) {
                if(self.videoView != nil){
                    self.track?.remove(self.videoView!)
                }
                self.track = nil
            }
            self.track = mediaStreamTrack as? RTCVideoTrack
            if(self.track != nil && self.videoView != nil){
                self.track?.add(self.videoView!)
            }
        }
    }
}
