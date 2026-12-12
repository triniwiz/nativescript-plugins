//
//  NSCRTCMediaDevices.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/24/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC
import ReplayKit
@objcMembers
@objc(NSCRTCMediaDevices)
public class NSCRTCMediaDevices: NSObject {
    private static let DEFAULT_HEIGHT = 480
    private static let DEFAULT_WIDTH = 640
    private static let DEFAULT_FPS = 15
    static var videoTrackcapturerMap : [String:NSCCapturer ] = [:]
    enum ErrorDomain: String {
        case videoPermissionDenied = "Video permission denied"
        case audioPermissionDenied = "Audio permission denied"
    }
    
    
    public class NSCCapturer {
        public var capturer: RTCCameraVideoCapturer?
        public var videoCapturer: RTCVideoCapturer?
        public var position: String
        public var width: Int = 0
        public var height: Int = 0
        public var screenSharing = false
        public var frameRate: Int = 25
        public var aspectRatio: Double = 0
        public var deviceId: String = ""
        
        
        init(capturer: RTCCameraVideoCapturer?, position: String) {
            self.capturer = capturer;
            self.position = position;
        }
        
    }
    
    private static func pick(_ value: Any?) -> Any? {
        if let dict = value as? [String: Any] {
            return dict["exact"] ?? dict["ideal"] ?? dict["max"] ?? dict["min"]
        }
        if let list = value as? [Any] {
            return list.first
        }
        return value
    }

    private static func intValue(_ value: Any?) -> Int? {
        return (pick(value) as? NSNumber)?.intValue
    }

    private static func stringValue(_ value: Any?) -> String? {
        return pick(value) as? String
    }

    private static func isExact(_ constraints: [String: Any], _ key: String) -> Bool {
        if (constraints[key + "Exact"] as? NSNumber)?.boolValue == true {
            return true
        }
        return (constraints[key] as? [String: Any])?["exact"] != nil
    }

    private static func selectCamera(_ constraints: [String: Any]) -> (AVCaptureDevice?, String?) {
        let devices = RTCCameraVideoCapturer.captureDevices()
        if devices.isEmpty {
            return (nil, "NotFoundError: no camera available")
        }
        if let deviceId = stringValue(constraints["deviceId"]), !deviceId.isEmpty {
            // Older releases reported the capture device index as the deviceId.
            if let match = devices.enumerated().first(where: { $0.element.uniqueID == deviceId || String($0.offset) == deviceId }) {
                return (match.element, nil)
            }
            if isExact(constraints, "deviceId") {
                return (nil, "OverconstrainedError: no camera matches deviceId")
            }
        }
        let facingMode = stringValue(constraints["facingMode"])
        let position: AVCaptureDevice.Position = facingMode == "environment" ? .back : .front
        if let match = devices.first(where: { $0.position == position }) {
            return (match, nil)
        }
        if facingMode != nil && isExact(constraints, "facingMode") {
            return (nil, "OverconstrainedError: no camera matches facingMode")
        }
        return (devices.first, nil)
    }

    private static func requestAccess(_ type: AVMediaType, needed: Bool, _ done: @escaping (Bool) -> Void) {
        if !needed {
            done(true)
            return
        }
        switch AVCaptureDevice.authorizationStatus(for: type) {
        case .authorized:
            done(true)
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: type) { granted in
                DispatchQueue.main.async {
                    done(granted)
                }
            }
        default:
            done(false)
        }
    }

    private static func microphoneLabel() -> String {
        let session = AVAudioSession.sharedInstance()
        return session.currentRoute.inputs.first?.portName ?? session.availableInputs?.first?.portName ?? "Microphone"
    }

    // Values may be plain or W3C-style ({ exact, ideal, max, min }); the JS side also flattens them.
    @objc public static func getUserMedia(constraints:NSCRTCMediaStreamConstraints,
                                          listener: @escaping (_ stream : NSCRTCMediaStream?, _ error : String?) -> ()){
        let factory = NSCRTCPeerConnection.factory
        let wantAudio = constraints.isAudioEnabled
        let wantVideo = constraints.isVideoEnabled
        
        if !wantAudio && !wantVideo {
            listener(NSCRTCMediaStream(mediaStream: factory.mediaStream(withStreamId: UUID().uuidString)) ,nil)
            return
        }

        let video = constraints.videoConstraints ?? [:]
        var camera: AVCaptureDevice?
        if wantVideo {
            let (device, error) = selectCamera(video)
            if let error = error {
                listener(nil, error)
                return
            }
            camera = device
        }

        requestAccess(.audio, needed: wantAudio) { audioGranted in
            if !audioGranted {
                listener(nil, "NotAllowedError: \(ErrorDomain.audioPermissionDenied.rawValue)")
                return
            }
            requestAccess(.video, needed: wantVideo) { videoGranted in
                if !videoGranted {
                    listener(nil, "NotAllowedError: \(ErrorDomain.videoPermissionDenied.rawValue)")
                    return
                }
                startUserMedia(factory: factory, audio: wantAudio, camera: camera, video: video, listener: listener)
            }
        }
    }

    private static func startUserMedia(factory: RTCPeerConnectionFactory, audio: Bool, camera: AVCaptureDevice?, video: [String: Any], listener: @escaping (_ stream : NSCRTCMediaStream?, _ error : String?) -> ()) {
        let localStream = factory.mediaStream(withStreamId: UUID().uuidString)

        if audio {
            let audioSource = factory.audioSource(with: RTCMediaConstraints.init(mandatoryConstraints: nil, optionalConstraints: nil))
            let audioTrack = factory.audioTrack(with: audioSource, trackId: UUID().uuidString)
            audioTrack.isEnabled = true
            NSCRTCMediaStreamTrack.labels[audioTrack.trackId] = microphoneLabel()
            localStream.addAudioTrack(audioTrack)
        }

        guard let camera = camera else {
            listener(NSCRTCMediaStream(mediaStream: localStream) ,nil)
            return
        }

        let videoSource = factory.videoSource()
        let capturer = RTCCameraVideoCapturer(delegate: videoSource)
        let videoTrack = factory.videoTrack(with: videoSource, trackId: UUID().uuidString)
        videoTrack.isEnabled = true

        let width = intValue(video["width"])
        let height = intValue(video["height"])
        let frameRate = intValue(video["frameRate"])

        guard let format = selectFormat(device: camera, width: width, height: height, frameRate: frameRate, capturer: capturer) else {
            listener(nil, "NotReadableError: the camera has no usable capture format")
            return
        }
        let fps = selectFps(format: format, frameRate: frameRate)
        let dimensions = CMVideoFormatDescriptionGetDimensions(format.formatDescription)
        let portrait = (height ?? 0) > (width ?? 0)

        localStream.addVideoTrack(videoTrack)

        capturer.startCapture(with: camera, format: format, fps: fps) { (e: Error?) in
            DispatchQueue.main.async {
                if let e = e {
                    listener(nil, "NotReadableError: \(e.localizedDescription)")
                    return
                }
                let cap = NSCCapturer(capturer: capturer, position: camera.position == .back ? "environment" : "user")
                cap.width = Int(portrait ? dimensions.height : dimensions.width)
                cap.height = Int(portrait ? dimensions.width : dimensions.height)
                cap.aspectRatio = cap.height > 0 ? Double(cap.width) / Double(cap.height) : 0
                cap.frameRate = fps
                cap.deviceId = camera.uniqueID
                self.videoTrackcapturerMap[videoTrack.trackId] = cap
                NSCRTCMediaStreamTrack.labels[videoTrack.trackId] = camera.localizedName
                listener(NSCRTCMediaStream(mediaStream: localStream) ,nil)
            }
        }
    }

    // Closest format to the requested size (either orientation) that can reach the requested frame rate.
    static func selectFormat(device: AVCaptureDevice, width: Int?, height: Int?, frameRate: Int?, capturer: RTCCameraVideoCapturer) -> AVCaptureDevice.Format? {
        let w = width ?? height.map { $0 * 4 / 3 } ?? DEFAULT_WIDTH
        let h = height ?? width.map { $0 * 3 / 4 } ?? DEFAULT_HEIGHT
        let long = Int32(max(w, h))
        let short = Int32(min(w, h))
        var selected: AVCaptureDevice.Format?
        var best = Int32.max
        for format in RTCCameraVideoCapturer.supportedFormats(for: device) {
            let dimension = CMVideoFormatDescriptionGetDimensions(format.formatDescription)
            var diff = abs(long - dimension.width) + abs(short - dimension.height)
            if let frameRate = frameRate, selectFpsForFormat(format: format) < Double(frameRate) {
                diff += 100_000
            }
            let pixelFormat = CMFormatDescriptionGetMediaSubType(format.formatDescription)
            if diff < best {
                selected = format
                best = diff
            } else if diff == best && pixelFormat == capturer.preferredOutputPixelFormat() {
                selected = format
            }
        }
        return selected
    }

    static func selectFps(format: AVCaptureDevice.Format, frameRate: Int?) -> Int {
        var minRate = Double.greatestFiniteMagnitude
        var maxRate = 0.0
        for range in format.videoSupportedFrameRateRanges {
            minRate = min(minRate, range.minFrameRate)
            maxRate = max(maxRate, range.maxFrameRate)
        }
        if maxRate <= 0 {
            return DEFAULT_FPS
        }
        let target = Double(frameRate ?? 30)
        return Int(min(max(target, minRate), maxRate))
    }
    
    @available(iOS 11.0, *)
    static func stopDisplayMedia(){
        let recorder = RPScreenRecorder.shared()
        if (recorder.isRecording) {
            recorder.stopCapture { (error) in
                if(error != nil){
                    print(error!.localizedDescription)
                }
            }
        }
    }
    
    
    @available(iOS 11.0, *)
    static func doStartRecording(recorder: RPScreenRecorder, factory: RTCPeerConnectionFactory, localStream: RTCMediaStream, listener: @escaping (_ stream : NSCRTCMediaStream?, _ error : String?) -> ()) {
        if (recorder.isAvailable) {
            let videoSource = factory.videoSource()
            let videoTrack = factory.videoTrack(with: videoSource, trackId: UUID().uuidString)
            videoTrack.isEnabled = true;
            let capturer = RTCVideoCapturer(delegate: videoSource)
            localStream.addVideoTrack(videoTrack)
            
            recorder.isMicrophoneEnabled = false
            recorder.startCapture(handler: { (sampleBuffer, bufferType, error) in
                if (bufferType == RPSampleBufferType.video) {
                    self.handleSourceBuffer(capturer: capturer, source: videoSource, sampleBuffer: sampleBuffer, sampleType: bufferType)
                }
            }) { (error) in
                if(error != nil){
                    DispatchQueue.main.async {
                        listener(nil , error!.localizedDescription)
                    }
                }else{
                    DispatchQueue.main.async {
                        let cap = NSCCapturer(capturer: nil, position: "environment")
                        cap.videoCapturer = capturer
                        cap.screenSharing = true
                        self.videoTrackcapturerMap[videoTrack.trackId] = cap
                        listener(NSCRTCMediaStream(mediaStream: localStream) ,nil)
                    }
                }
            }
            
        } else {
            listener(nil,"Screen recorder is not available!")
            return
        }
    }
    
    @objc public static func getDisplayMedia(constraints:NSCRTCMediaStreamConstraints,
                                             listener: @escaping (_ stream : NSCRTCMediaStream?, _ error : String?) -> ()){
        
        if #available(iOS 11.0, *){
            let factory = NSCRTCPeerConnection.factory
            
            let localStream = factory.mediaStream(withStreamId: UUID().uuidString)
            
            
            if (!NSCAVCaptureState.isAudioDisabled()) {
                let audioTrackId = UUID().uuidString
                let audioSource = factory.audioSource(with: RTCMediaConstraints.init(mandatoryConstraints: nil, optionalConstraints: nil))
                let audioTrack = factory.audioTrack(with: audioSource, trackId: audioTrackId)
                audioTrack.isEnabled = true
                localStream.addAudioTrack(audioTrack)
                if(NSCAVCaptureState.isVideoDisabled()){
                    listener(NSCRTCMediaStream(mediaStream: localStream) ,nil)
                }
            } else {
                listener(nil,ErrorDomain.audioPermissionDenied.rawValue)
                return
            }
            
            let recorder = RPScreenRecorder.shared()
            if(recorder.isRecording){
                recorder.stopCapture { (error) in
                    if(error == nil){
                        doStartRecording(recorder: recorder, factory: factory, localStream: localStream, listener: listener)
                    }else{
                        print("getDisplayMedia", error!.localizedDescription)
                    }
                }
            }else if(recorder.isAvailable){
                doStartRecording(recorder: recorder, factory: factory, localStream: localStream, listener: listener)
            }else{
                listener(nil,"Screen recorder is not available!")
                return
            }
            
        }else{
            listener(nil,"Screen recorder is not available!")
            return
        }
        
        
    }
    
    @available(iOS 11.0, *)
    static func handleSourceBuffer(capturer:RTCVideoCapturer, source: RTCVideoSource,sampleBuffer:CMSampleBuffer,sampleType: RPSampleBufferType) {
        if (CMSampleBufferGetNumSamples(sampleBuffer) != 1 || !CMSampleBufferIsValid(sampleBuffer) ||
            !CMSampleBufferDataIsReady(sampleBuffer)) {
            return;
        }
        
        let pixelBuffer = CMSampleBufferGetImageBuffer(sampleBuffer);
        if (pixelBuffer == nil) {
            return;
        }
        
        let width = CVPixelBufferGetWidth(pixelBuffer!);
        let height = CVPixelBufferGetHeight(pixelBuffer!);
        
        source.adaptOutputFormat(toWidth: Int32(width/2), height: Int32(height/2), fps: 8)
        
        let rtcPixelBuffer = RTCCVPixelBuffer(pixelBuffer: pixelBuffer!)
        let timeStampNs =
            CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sampleBuffer)) * Float64(NSEC_PER_SEC)
        let videoFrame =  RTCVideoFrame(buffer: rtcPixelBuffer, rotation: RTCVideoRotation._0, timeStampNs: Int64(timeStampNs))
        source.capturer(capturer, didCapture: videoFrame)
    }
    
    @objc public static func selectFormatForDevice(
        device: AVCaptureDevice,
        width: Int32,
        height: Int32,
        capturer: RTCCameraVideoCapturer
        )-> AVCaptureDevice.Format {
        
        let targetHeight = height
        let targetWidth = width
        
        var selectedFormat: AVCaptureDevice.Format?
        var currentDiff = Int32.max
        
        let supportedFormats = RTCCameraVideoCapturer.supportedFormats(for: device)
        
        for format in supportedFormats {
            let dimension: CMVideoDimensions = CMVideoFormatDescriptionGetDimensions(
                format.formatDescription
            )
            let diff =
                abs(targetWidth - dimension.width) +
                    abs(targetHeight - dimension.height)
            let pixelFormat = CMFormatDescriptionGetMediaSubType(format.formatDescription)
            if (diff < currentDiff) {
                selectedFormat = format
                currentDiff = diff
            }else if(diff == currentDiff && pixelFormat == capturer.preferredOutputPixelFormat()){
                selectedFormat = format
            }
        }
        
        
        return selectedFormat!
    }
    
    @objc public static func selectFpsForFormat(format: AVCaptureDevice.Format) -> Double {
        var maxFrameRate = 0.0
        for fpsRange in format.videoSupportedFrameRateRanges{
            maxFrameRate = fmax(maxFrameRate, fpsRange.maxFrameRate)
        }
        return maxFrameRate
    }
    
    
    @objc public static func enumerateDevices() -> [String]{
        var devices: [String] = []
        let encoder = JSONEncoder()
        if(!NSCAVCaptureState.isVideoDisabled()){
            let captureDevices = RTCCameraVideoCapturer.captureDevices()
            for captureDevice in captureDevices {
                var device: [String:String] = [:]
                if(captureDevice.position == AVCaptureDevice.Position.front){
                    device["facing"] = "front"
                }
                
                if(captureDevice.position == AVCaptureDevice.Position.back){
                    device["facing"] = "environment"
                }

                device["deviceId"] =  captureDevice.uniqueID
                device["groupId"]  = ""
                device["label"] = captureDevice.localizedName
                device["kind"] = "videoinput"
                do {
                    let json = try encoder.encode(device)
                    let raw = String(data: json, encoding: .utf8) ?? ""
                    if(!raw.isEmpty){
                        devices.append(raw)
                    }
                } catch {}
            }
        }

        var audio: [String: String] = [:]
        audio["deviceId"] = "audio-1"
        audio["groupId"] = ""
        audio["label"] = "Audio"
        audio["kind"]  = "audioinput"
        do {
            let json = try encoder.encode(audio)
            let raw = String(data: json, encoding: .utf8) ?? ""
            if(!raw.isEmpty){
                devices.append(raw)
            }
        } catch {}
        
        return devices
    }
}
