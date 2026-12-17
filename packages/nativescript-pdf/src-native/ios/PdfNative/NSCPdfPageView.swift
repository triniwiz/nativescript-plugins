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
  }

  public override func layoutSubviews() {
    super.layoutSubviews()
    let size = bounds.size
    if size != layoutSize {
      layoutSize = size
      tiledView.frame = bounds
      previewLayer.frame = bounds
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
  }

  /// Releases rendered tiles of an offscreen view.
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
    let x0 = floor(clamped.minX * s) / s
    let y0 = floor(clamped.minY * s) / s
    let x1 = ceil(clamped.maxX * s) / s
    let y1 = ceil(clamped.maxY * s) / s
    let tile = CGRect(x: x0, y: y0, width: x1 - x0, height: y1 - y0)
    guard tile.width > 0, tile.height > 0 else { return }

    guard let image = document.renderTileWithViewportOffset(
      Int32(page),
      viewportWidth: size.width,
      viewportHeight: size.height,
      scale: s * size.width / pdfWidth,
      x: tile.minX,
      y: size.height - tile.maxY,
      width: tile.width,
      height: tile.height
    ) else { return }

    stateLock.lock()
    let valid = generation == _generation
    stateLock.unlock()
    guard valid else { return }

    context.saveGState()
    context.translateBy(x: tile.minX, y: tile.maxY)
    context.scaleBy(x: 1, y: -1)
    context.draw(image, in: CGRect(origin: .zero, size: tile.size))
    context.restoreGState()
  }
}
