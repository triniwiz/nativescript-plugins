import AVFoundation
import Accelerate
import UIKit
import WebRTC

@objc(NSCVideoLayerView)
@objcMembers public class NSCVideoLayerView: UIView, RTCVideoRenderer {
    public weak var delegate: RTCVideoViewDelegate?

    public var videoGravity: AVLayerVideoGravity {
        get { displayLayer.videoGravity }
        set { displayLayer.videoGravity = newValue }
    }

    private let displayLayer = AVSampleBufferDisplayLayer()
    private var rotation = RTCVideoRotation._0

    private let lock = NSLock()
    private var showing = true
    private var lastRotation = RTCVideoRotation._0
    private var lastSize = CGSize.zero
    private var format: CMVideoFormatDescription?
    private var pool: CVPixelBufferPool?
    private var poolKey = ""

    public override init(frame: CGRect) {
        super.init(frame: frame)
        setUp()
    }

    public required init?(coder: NSCoder) {
        super.init(coder: coder)
        setUp()
    }

    private func setUp() {
        isUserInteractionEnabled = false
        displayLayer.videoGravity = .resizeAspect
        layer.addSublayer(displayLayer)
    }

    public override func layoutSubviews() {
        super.layoutSubviews()
        placeLayer()
    }

    private func placeLayer() {
        let sideways = rotation == ._90 || rotation == ._270
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        displayLayer.setAffineTransform(CGAffineTransform(rotationAngle: CGFloat(rotation.rawValue) * .pi / 180))
        displayLayer.bounds = CGRect(
            origin: .zero, size: sideways ? CGSize(width: bounds.height, height: bounds.width) : bounds.size)
        displayLayer.position = CGPoint(x: bounds.midX, y: bounds.midY)
        CATransaction.commit()
    }

    public func clear() {
        lock.lock()
        showing = false
        lock.unlock()
        if #available(iOS 17.0, tvOS 17.0, *) {
            displayLayer.sampleBufferRenderer.flush(removingDisplayedImage: true)
        } else {
            displayLayer.flushAndRemoveImage()
        }
    }

    public func resume() {
        lock.lock()
        showing = true
        lock.unlock()
    }

    public func setSize(_ size: CGSize) {}

    public func renderFrame(_ frame: RTCVideoFrame?) {
        guard let frame = frame else { return }
        lock.lock()
        defer { lock.unlock() }
        guard showing, let buffer = pixelBuffer(of: frame), let sample = sampleBuffer(of: buffer) else { return }
        noticeGeometry(of: frame)
        if #available(iOS 17.0, tvOS 17.0, *) {
            enqueue(sample, in: displayLayer.sampleBufferRenderer)
        } else {
            enqueue(sample, in: displayLayer)
        }
    }

    private func enqueue(_ sample: CMSampleBuffer, in renderer: AVQueuedSampleBufferRendering) {
        if (renderer as? AVSampleBufferDisplayLayer)?.status == .failed {
            renderer.flush()
        } else if #available(iOS 17.0, tvOS 17.0, *), (renderer as? AVSampleBufferVideoRenderer)?.status == .failed {
            renderer.flush()
        }
        renderer.enqueue(sample)
    }

    private func noticeGeometry(of frame: RTCVideoFrame) {
        let sideways = frame.rotation == ._90 || frame.rotation == ._270
        let size = sideways
            ? CGSize(width: Int(frame.height), height: Int(frame.width))
            : CGSize(width: Int(frame.width), height: Int(frame.height))
        let rotated = frame.rotation != lastRotation
        let resized = size != lastSize
        guard rotated || resized else { return }
        lastRotation = frame.rotation
        lastSize = size
        let newRotation = frame.rotation
        DispatchQueue.main.async { [weak self] in
            guard let self = self else { return }
            if rotated {
                self.rotation = newRotation
                self.placeLayer()
            }
            if resized {
                self.delegate?.videoView(self, didChangeVideoSize: size)
            }
        }
    }

    private func pixelBuffer(of frame: RTCVideoFrame) -> CVPixelBuffer? {
        guard let native = frame.buffer as? RTCCVPixelBuffer else {
            return convert(frame.buffer.toI420())
        }
        if !native.requiresCropping() {
            tagColors(of: native.pixelBuffer)
            return native.pixelBuffer
        }
        guard let output = makeBuffer(
            width: Int(native.cropWidth), height: Int(native.cropHeight),
            format: CVPixelBufferGetPixelFormatType(native.pixelBuffer)) else { return nil }
        let length = native.bufferSizeForCroppingAndScaling(toWidth: native.cropWidth, height: native.cropHeight)
        var scratch = [UInt8](repeating: 0, count: Int(length))
        let cropped = scratch.withUnsafeMutableBufferPointer {
            native.cropAndScale(to: output, withTempBuffer: $0.baseAddress)
        }
        guard cropped else { return nil }
        CVBufferPropagateAttachments(native.pixelBuffer, output)
        tagColors(of: output)
        return output
    }

    private func convert(_ planes: RTCI420BufferProtocol) -> CVPixelBuffer? {
        let width = Int(planes.width), height = Int(planes.height)
        guard let output = makeBuffer(width: width, height: height, format: kCVPixelFormatType_32BGRA),
              var conversion = Self.conversion,
              CVPixelBufferLockBaseAddress(output, []) == kCVReturnSuccess else { return nil }
        defer { CVPixelBufferUnlockBaseAddress(output, []) }
        func plane(_ data: UnsafePointer<UInt8>, _ width: Int, _ height: Int, _ stride: Int32) -> vImage_Buffer {
            vImage_Buffer(
                data: UnsafeMutableRawPointer(mutating: data), height: vImagePixelCount(height),
                width: vImagePixelCount(width), rowBytes: Int(stride))
        }
        var y = plane(planes.dataY, width, height, planes.strideY)
        var u = plane(planes.dataU, Int(planes.chromaWidth), Int(planes.chromaHeight), planes.strideU)
        var v = plane(planes.dataV, Int(planes.chromaWidth), Int(planes.chromaHeight), planes.strideV)
        var bgra = vImage_Buffer(
            data: CVPixelBufferGetBaseAddress(output), height: vImagePixelCount(height),
            width: vImagePixelCount(width), rowBytes: CVPixelBufferGetBytesPerRow(output))
        let order: [UInt8] = [3, 2, 1, 0]
        let result = vImageConvert_420Yp8_Cb8_Cr8ToARGB8888(
            &y, &u, &v, &bgra, &conversion, order, 255, vImage_Flags(kvImageNoFlags))
        return result == kvImageNoError ? output : nil
    }

    private static let conversion: vImage_YpCbCrToARGB? = {
        var range = vImage_YpCbCrPixelRange(
            Yp_bias: 16, CbCr_bias: 128, YpRangeMax: 235, CbCrRangeMax: 240, YpMax: 235, YpMin: 16, CbCrMax: 240, CbCrMin: 16)
        var info = vImage_YpCbCrToARGB()
        let result = vImageConvert_YpCbCrToARGB_GenerateConversion(
            kvImage_YpCbCrToARGBMatrix_ITU_R_601_4, &range, &info, kvImage420Yp8_Cb8_Cr8, kvImageARGB8888,
            vImage_Flags(kvImageNoFlags))
        return result == kvImageNoError ? info : nil
    }()

    private func makeBuffer(width: Int, height: Int, format: OSType) -> CVPixelBuffer? {
        let key = "\(width)x\(height) \(format)"
        if key != poolKey {
            let attributes: [CFString: Any] = [
                kCVPixelBufferWidthKey: width,
                kCVPixelBufferHeightKey: height,
                kCVPixelBufferPixelFormatTypeKey: format,
                kCVPixelBufferIOSurfacePropertiesKey: [:] as [String: Any],
            ]
            pool = nil
            CVPixelBufferPoolCreate(nil, nil, attributes as CFDictionary, &pool)
            poolKey = key
        }
        guard let pool = pool else { return nil }
        var buffer: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer)
        return buffer
    }

    private func tagColors(of buffer: CVPixelBuffer) {
        let tagged: Bool
        if #available(iOS 15.0, tvOS 15.0, *) {
            tagged = CVBufferCopyAttachment(buffer, kCVImageBufferYCbCrMatrixKey, nil) != nil
        } else {
            tagged = CVBufferGetAttachment(buffer, kCVImageBufferYCbCrMatrixKey, nil) != nil
        }
        guard !tagged else { return }
        let hd = CVPixelBufferGetHeight(buffer) >= 720
        CVBufferSetAttachment(
            buffer, kCVImageBufferYCbCrMatrixKey,
            hd ? kCVImageBufferYCbCrMatrix_ITU_R_709_2 : kCVImageBufferYCbCrMatrix_ITU_R_601_4, .shouldPropagate)
        CVBufferSetAttachment(
            buffer, kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_709_2, .shouldPropagate)
        CVBufferSetAttachment(
            buffer, kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_sRGB, .shouldPropagate)
    }

    private func sampleBuffer(of buffer: CVPixelBuffer) -> CMSampleBuffer? {
        if format.map({ !CMVideoFormatDescriptionMatchesImageBuffer($0, imageBuffer: buffer) }) ?? true {
            format = nil
            CMVideoFormatDescriptionCreateForImageBuffer(
                allocator: nil, imageBuffer: buffer, formatDescriptionOut: &format)
        }
        guard let format = format else { return nil }
        var timing = CMSampleTimingInfo(
            duration: .invalid, presentationTimeStamp: CMClockGetTime(CMClockGetHostTimeClock()), decodeTimeStamp: .invalid)
        var sample: CMSampleBuffer?
        CMSampleBufferCreateReadyWithImageBuffer(
            allocator: nil, imageBuffer: buffer, formatDescription: format, sampleTiming: &timing, sampleBufferOut: &sample)
        if let sample = sample,
           let list = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: true), CFArrayGetCount(list) > 0 {
            let attachments = unsafeBitCast(CFArrayGetValueAtIndex(list, 0), to: CFMutableDictionary.self)
            CFDictionarySetValue(
                attachments, Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(),
                Unmanaged.passUnretained(kCFBooleanTrue).toOpaque())
        }
        return sample
    }
}
