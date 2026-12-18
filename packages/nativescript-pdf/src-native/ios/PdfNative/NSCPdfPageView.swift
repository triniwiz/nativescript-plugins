//
//  NSCPdfPageView.swift
//  PdfNative
//
//  Created by Osei Fortune on 3/09/2025.
//

import UIKit

final class NSCPdfTileLayer: CATiledLayer {
  override class func fadeDuration() -> CFTimeInterval {
    return 0.0
  }
}

protocol NSCPdfTileViewDataSource: AnyObject {
  /// `zoomScale` is the tile's pixels per point, device scale included.
  func tileView(_ tileView: NSCPdfTileView, drawTile rect: CGRect, zoomScale: CGFloat, in context: CGContext)
}

final class NSCPdfTileView: UIView {
  weak var dataSource: NSCPdfTileViewDataSource?

  override class var layerClass: AnyClass {
    return NSCPdfTileLayer.self
  }

  private var tiledLayer: NSCPdfTileLayer {
    return layer as! NSCPdfTileLayer
  }

  override init(frame: CGRect) {
    super.init(frame: frame)
    isOpaque = false
    backgroundColor = .clear
    let scale = UIScreen.main.scale
    contentScaleFactor = scale
    tiledLayer.contentsScale = scale
    tiledLayer.tileSize = CGSize(width: 256 * scale, height: 256 * scale)
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  /// Highest zoom the tiles stay sharp at.
  var maximumZoomScale: CGFloat = 1 {
    didSet {
      let levels = Int(ceil(log2(max(1, maximumZoomScale)))) + 1
      if tiledLayer.levelsOfDetail != levels {
        tiledLayer.levelsOfDetail = levels
        tiledLayer.levelsOfDetailBias = levels - 1
      }
    }
  }

  /// Drops every rendered tile so a reused view never shows the previous page.
  func clearTiles() {
    layer.contents = nil
    layer.setNeedsDisplay()
  }

  override func draw(_ rect: CGRect) {
    guard let context = UIGraphicsGetCurrentContext() else { return }
    let ctm = context.ctm
    dataSource?.tileView(self, drawTile: rect, zoomScale: sqrt(ctm.a * ctm.a + ctm.c * ctm.c), in: context)
  }
}

/// A reusable view for one page: a low-res preview layer under a tiled layer that renders
/// full-resolution tiles for the current zoom level.
@objcMembers
@objc(NSCPdfPageView)
public class NSCPdfPageView: UIView {

  private let tiledView = NSCPdfTileView(frame: .zero)
  private let previewLayer = CALayer()
  private var layoutSize: CGSize = .zero
  let highlightLayer = CAShapeLayer()
  let currentLayer = CAShapeLayer()
  let selectionLayer = CAShapeLayer()

  private let stateLock = NSLock()
  private weak var _document: NSCPdfDocument?
  private var _pageIndex = -1
  private var _size: CGSize = .zero
  private var _pdfWidth: CGFloat = 0
  private var _generation = 0
  private var _needsTileRefresh = false

  weak var renderer: NSCPdfPreviewRenderer?

  /// Page shown by this view; main thread only.
  private(set) var displayedPage = -1

  public var pageIndex: Int {
    stateLock.lock(); defer { stateLock.unlock() }
    return _pageIndex
  }

  public var document: NSCPdfDocument? {
    stateLock.lock(); defer { stateLock.unlock() }
    return _document
  }

  public override init(frame: CGRect) {
    super.init(frame: frame)
    setup()
  }

  required init?(coder: NSCoder) {
    super.init(coder: coder)
    setup()
  }

  private func setup() {
    backgroundColor = .white
    layer.shadowColor = UIColor.black.cgColor
    layer.shadowOffset = CGSize(width: 0, height: 2)
    layer.shadowOpacity = 0.2
    layer.shadowRadius = 4

    let noActions: [String: CAAction] = [
      "contents": NSNull(), "bounds": NSNull(), "position": NSNull(), "frame": NSNull()
    ]
    previewLayer.actions = noActions
    previewLayer.contentsGravity = .resize
    previewLayer.minificationFilter = .linear
    previewLayer.magnificationFilter = .linear
    layer.addSublayer(previewLayer)

    tiledView.dataSource = self
    tiledView.maximumZoomScale = 5
    addSubview(tiledView)

    let shapeActions: [String: CAAction] = [
      "path": NSNull(), "fillColor": NSNull(), "bounds": NSNull(), "position": NSNull(), "frame": NSNull(), "hidden": NSNull()
    ]
    for overlay in [highlightLayer, currentLayer, selectionLayer] {
      overlay.actions = shapeActions
      overlay.isHidden = true
      layer.addSublayer(overlay)
    }
  }

  /// Paths are in this view's coordinates; nil hides the layer.
  func setOverlay(_ overlay: CAShapeLayer, path: CGPath?) {
    overlay.path = path
    overlay.isHidden = path == nil
  }

  public override func layoutSubviews() {
    super.layoutSubviews()
    let size = bounds.size
    if size != layoutSize {
      layoutSize = size
      tiledView.frame = bounds
      previewLayer.frame = bounds
      highlightLayer.frame = bounds
      currentLayer.frame = bounds
      selectionLayer.frame = bounds
      layer.shadowPath = CGPath(rect: bounds, transform: nil)
    }
  }

  var maximumZoomScale: CGFloat {
    get { tiledView.maximumZoomScale }
    set { tiledView.maximumZoomScale = newValue }
  }

  func configure(document: NSCPdfDocument, pageIndex: Int, frame: CGRect, pdfWidth: CGFloat, preview: CGImage?) {
    let changed = displayedPage != pageIndex || self.document !== document || frame.size != bounds.size
    self.frame = frame
    guard changed else { return }
    displayedPage = pageIndex
    stateLock.lock()
    _document = document
    _pageIndex = pageIndex
    _size = frame.size
    _pdfWidth = pdfWidth
    _generation &+= 1
    _needsTileRefresh = false
    stateLock.unlock()
    previewLayer.contents = preview
    tiledView.clearTiles()
  }

  func setPreview(_ image: CGImage) {
    previewLayer.contents = image
  }

  var hasPreview: Bool {
    return previewLayer.contents != nil
  }

  func prepareForReuse() {
    displayedPage = -1
    stateLock.lock()
    _document = nil
    _pageIndex = -1
    _generation &+= 1
    _needsTileRefresh = false
    stateLock.unlock()
    previewLayer.contents = nil
    setOverlay(highlightLayer, path: nil)
    setOverlay(currentLayer, path: nil)
    setOverlay(selectionLayer, path: nil)
  }

  func releaseTiles() {
    tiledView.layer.contents = nil
  }

  /// Redraws tiles that were skipped during a fast scroll.
  func refreshTilesIfNeeded() {
    stateLock.lock()
    let refresh = _needsTileRefresh
    _needsTileRefresh = false
    stateLock.unlock()
    if refresh {
      tiledView.setNeedsDisplay()
    }
  }
}

extension NSCPdfPageView: NSCPdfTileViewDataSource {

  func tileView(_ tileView: NSCPdfTileView, drawTile rect: CGRect, zoomScale: CGFloat, in context: CGContext) {
    stateLock.lock()
    let document = _document
    let page = _pageIndex
    let size = _size
    let pdfWidth = _pdfWidth
    let generation = _generation
    stateLock.unlock()

    guard let document = document, page >= 0, size.width > 0, size.height > 0, pdfWidth > 0 else { return }

    if renderer?.isFastScrolling == true {
      stateLock.lock()
      if generation == _generation {
        _needsTileRefresh = true
      }
      stateLock.unlock()
      return
    }

    let clamped = rect.intersection(CGRect(origin: .zero, size: size))
    guard !clamped.isNull, clamped.width > 0, clamped.height > 0 else { return }

    let s = max(zoomScale, 1)
    let x0 = Int(floor(clamped.minX * s))
    let y0 = Int(floor(clamped.minY * s))
    let width = Int(ceil(clamped.maxX * s)) - x0
    let height = Int(ceil(clamped.maxY * s)) - y0
    guard width > 0, height > 0 else { return }

    let stride = width * 4
    let length = stride * height
    let flags = renderer?.renderFlags ?? (annotations: true, forms: true)
    let buffer = NSCPdfTileBufferPool.shared.take(length)
    guard document.renderTile(page, scale: s * size.width / pdfWidth, originX: x0, originY: y0, width: width, height: height, stride: stride, buffer: buffer.pointer, length: length, annotations: flags.annotations, forms: flags.forms) else {
      NSCPdfTileBufferPool.shared.give(buffer)
      return
    }
    guard let image = NSCPdfDocument.makeImage(buffer.pointer, width: width, height: height, release: { _ in NSCPdfTileBufferPool.shared.give(buffer) }) else { return }

    stateLock.lock()
    let valid = generation == _generation
    stateLock.unlock()
    guard valid else { return }

    let tile = CGRect(x: CGFloat(x0) / s, y: CGFloat(y0) / s, width: CGFloat(width) / s, height: CGFloat(height) / s)
    context.saveGState()
    context.translateBy(x: tile.minX, y: tile.maxY)
    context.scaleBy(x: 1, y: -1)
    context.draw(image, in: CGRect(origin: .zero, size: tile.size))
    context.restoreGState()
  }
}

/// Reuses tile pixel buffers across draws; buffers come back when their image is released.
final class NSCPdfTileBufferPool {
  static let shared = NSCPdfTileBufferPool()
  private static let maxPooled = 4

  final class Buffer {
    let pointer: UnsafeMutableRawPointer
    let capacity: Int
    init(_ capacity: Int) {
      self.capacity = capacity
      pointer = UnsafeMutableRawPointer.allocate(byteCount: capacity, alignment: 16)
    }
    deinit {
      pointer.deallocate()
    }
  }

  private let lock = NSLock()
  private var buffers: [Buffer] = []

  func take(_ length: Int) -> Buffer {
    lock.lock()
    var best = -1
    for i in buffers.indices where buffers[i].capacity >= length {
      if best < 0 || buffers[i].capacity < buffers[best].capacity {
        best = i
      }
    }
    if best >= 0 {
      let buffer = buffers.remove(at: best)
      lock.unlock()
      return buffer
    }
    lock.unlock()
    return Buffer(length)
  }

  func give(_ buffer: Buffer) {
    lock.lock()
    if buffers.count < NSCPdfTileBufferPool.maxPooled {
      buffers.append(buffer)
    } else if let smallest = buffers.indices.min(by: { buffers[$0].capacity < buffers[$1].capacity }), buffers[smallest].capacity < buffer.capacity {
      buffers[smallest] = buffer
    }
    lock.unlock()
  }

  func trim() {
    lock.lock()
    buffers.removeAll()
    lock.unlock()
  }
}
