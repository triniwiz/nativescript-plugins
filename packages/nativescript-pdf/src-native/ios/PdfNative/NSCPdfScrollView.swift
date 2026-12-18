//
//  NSCPdfScrollView.swift
//  PdfNative
//
//  Created by Osei Fortune on 3/09/2025.
//

import UIKit

@objc(NSCPdfFitMode)
public enum NSCPdfFitMode: Int {
  case width = 0
  case page = 1
}

@objc(NSCPdfScrollDirection)
public enum NSCPdfScrollDirection: Int {
  case vertical = 0
  case horizontal = 1
}

/// Scrolls and zooms a document. Page frames are plain rects; page views exist only for the
/// visible pages plus one on each side and are recycled as the user scrolls.
@objc(NSCPdfScrollView)
@objcMembers
public class NSCPdfScrollView: UIScrollView, UIScrollViewDelegate {

  private static let loadQueue = DispatchQueue(label: "io.github.triniwiz.plugins.pdf.load", qos: .userInitiated)

  let documentView = UIView()
  var pdfSizes: [CGSize] = []
  var pageFrames: [CGRect] = []
  var activeViews: [NSCPdfPageView] = []
  private var reusePool: [NSCPdfPageView] = []
  private var activeRange: Range<Int> = 0..<0
  private let renderer = NSCPdfPreviewRenderer()
  private var layoutSize: CGSize = .zero
  private var memoryObserver: NSObjectProtocol?

  private var lastScrollTime: CFTimeInterval = 0
  private var lastScrollOffset: CGFloat = 0
  private var fastScrolling = false
  private var idleLink: CADisplayLink?
  private var isUserScrolling = false
  private var reportedZoom: CGFloat = 1

  private var loadGeneration = 0
  private var downloadTask: URLSessionDownloadTask?

  public var onLoaded: ((NSCPdfDocument) -> Void)?
  public var onError: ((Error?) -> Void)?
  public var onPageChange: ((Int) -> Void)?
  public var onZoomChange: ((CGFloat) -> Void)?
  public var onLoadProgress: ((Int64, Int64) -> Void)?
  public var onScrollStateChange: ((Bool) -> Void)?
  public var onLinkTap: ((String) -> Void)?
  public var onSearchProgress: ((Int, Int, Int) -> Void)?
  public var onSearchFinished: ((Int, Bool) -> Void)?
  public var onSearchMatchChanged: ((Int) -> Void)?
  /// 0-based page (-1 when cleared), text and packed view-space rects.
  public var onSelectionChanged: ((Int, String, NSData) -> Void)?

  public var linksEnabled = true
  public var textSelectionEnabled = true {
    didSet {
      longPressRecognizer.isEnabled = textSelectionEnabled
      if !textSelectionEnabled { clearSelection() }
    }
  }
  /// User pinch zoom; `zoomTo` still works.
  public var zoomEnabled = true {
    didSet { pinchGestureRecognizer?.isEnabled = zoomEnabled }
  }
  public var doubleTapZoomEnabled = true {
    didSet { doubleTapRecognizer.isEnabled = doubleTapZoomEnabled }
  }
  /// The Copy action and shortcut; selection is unaffected.
  public var copyEnabled = true {
    didSet {
      if !copyEnabled { hideMenu() }
    }
  }
  public var searchHighlightsEnabled = true {
    didSet {
      if searchHighlightsEnabled != oldValue { refreshOverlays() }
    }
  }
  /// Re-renders visible pages and drops cached previews when changed.
  public func setRenderFlags(_ annotations: Bool, _ forms: Bool) {
    let current = renderer.renderFlags
    guard current.annotations != annotations || current.forms != forms else { return }
    renderer.setRenderFlags(annotations: annotations, forms: forms)
    recycleAll()
    updateVisiblePages(force: true)
  }

  public var annotationsEnabled: Bool {
    return renderer.renderFlags.annotations
  }

  public var formsEnabled: Bool {
    return renderer.renderFlags.forms
  }
  public var searchHighlightColor = UIColor(red: 1, green: 214.0 / 255.0, blue: 0, alpha: 0.4) {
    didSet { refreshOverlays() }
  }
  public var searchCurrentColor = UIColor(red: 1, green: 120.0 / 255.0, blue: 0, alpha: 0.55) {
    didSet { refreshOverlays() }
  }
  public var selectionColor = UIColor(red: 0, green: 0.48, blue: 1, alpha: 0.3) {
    didSet { refreshOverlays() }
  }

  var searchTask: NSCPdfSearchTask?
  var searchGeneration = 0
  var matches: [NSCPdfMatch] = []
  var pageMatches: [Int: [Int]] = [:]
  var matchIndex = -1
  var lastProgress: CFTimeInterval = 0
  var searchedPages = 0
  var searchPageTotal = 0

  var selectionPage = -1
  var selectionStart = 0
  var selectionEnd = 0
  var selectionRects: [CGRect] = []
  let startHandle = NSCPdfSelectionHandle(start: true)
  let endHandle = NSCPdfSelectionHandle(start: false)
  let tapRecognizer = UITapGestureRecognizer()
  let doubleTapRecognizer = UITapGestureRecognizer()
  let longPressRecognizer = UILongPressGestureRecognizer()
  var editMenu: AnyObject?
  let gestureFilter = NSCPdfGestureFilter()

  public override var canBecomeFirstResponder: Bool {
    return selectionPage >= 0
  }

  public override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
    if action == #selector(copy(_:)) {
      return copyEnabled && selectionPage >= 0
    }
    return false
  }

  public override func copy(_ sender: Any?) {
    guard copyEnabled else { return }
    let text = selectedText
    if !text.isEmpty {
      UIPasteboard.general.string = text
    }
    hideMenu()
  }

  public var document: NSCPdfDocument? {
    didSet {
      documentChanged()
    }
  }

  public var fitMode: NSCPdfFitMode = .width {
    didSet {
      if fitMode != oldValue { relayout(preservePosition: true) }
    }
  }

  public var scrollDirection: NSCPdfScrollDirection = .vertical {
    didSet {
      if scrollDirection != oldValue { relayout(preservePosition: true) }
    }
  }

  public var pageSpacing: CGFloat = 16 {
    didSet {
      if pageSpacing != oldValue { relayout(preservePosition: true) }
    }
  }

  public var pageBackgroundColor: UIColor = .white {
    didSet {
      for view in activeViews { view.backgroundColor = pageBackgroundColor }
      for view in reusePool { view.backgroundColor = pageBackgroundColor }
    }
  }

  public var pageSnapping = false {
    didSet {
      decelerationRate = pageSnapping ? .fast : .normal
    }
  }

  public var pageCount: Int {
    return pdfSizes.count
  }

  private var _currentPage = 0

  /// 1-based page that fills most of the viewport; setting it scrolls without animation.
  public var currentPage: Int {
    get { _currentPage }
    set { goToPage(newValue, animated: false) }
  }

  public override var maximumZoomScale: CGFloat {
    didSet {
      pinchGestureRecognizer?.isEnabled = zoomEnabled
      for view in activeViews { view.maximumZoomScale = maximumZoomScale }
      for view in reusePool { view.maximumZoomScale = maximumZoomScale }
    }
  }

  public override init(frame: CGRect) {
    super.init(frame: frame)
    setup()
  }

  required init?(coder: NSCoder) {
    super.init(coder: coder)
    setup()
  }

  deinit {
    downloadTask?.cancel()
    idleLink?.invalidate()
    if let memoryObserver = memoryObserver {
      NotificationCenter.default.removeObserver(memoryObserver)
    }
  }

  private func setup() {
    delegate = self
    backgroundColor = .clear
    contentInsetAdjustmentBehavior = .never
    showsVerticalScrollIndicator = true
    showsHorizontalScrollIndicator = true
    alwaysBounceVertical = false
    alwaysBounceHorizontal = false
    bouncesZoom = true
    minimumZoomScale = 1
    maximumZoomScale = 5
    documentView.backgroundColor = .clear
    addSubview(documentView)

    setupInteraction()

    renderer.onReady = { [weak self] page, image in
      guard let self = self else { return }
      for view in self.activeViews where view.displayedPage == page {
        view.setPreview(image)
      }
    }

    memoryObserver = NotificationCenter.default.addObserver(
      forName: UIApplication.didReceiveMemoryWarningNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.trimMemory()
    }
  }

  /// Drops cached previews and the views kept for reuse.
  public func trimMemory() {
    renderer.cache.removeAllObjects()
    NSCPdfTileBufferPool.shared.trim()
    for view in reusePool {
      view.removeFromSuperview()
    }
    reusePool.removeAll()
  }

  /// Cancels a pending load or download; its result is discarded.
  public func cancelLoad() {
    loadGeneration &+= 1
    downloadTask?.cancel()
    downloadTask = nil
  }

  private func beginLoad() -> Int {
    cancelLoad()
    return loadGeneration
  }

  private func finishLoad(_ generation: Int, _ document: NSCPdfDocument?, _ error: Error?) {
    guard generation == loadGeneration else { return }
    downloadTask = nil
    if let document = document {
      self.document = document
      onLoaded?(document)
    } else {
      onError?(error)
    }
  }

  private static func error(_ code: Int, _ message: String) -> NSError {
    return NSError(domain: "NSCPdfScrollView", code: code, userInfo: [NSLocalizedDescriptionKey: message])
  }

  public func loadFromBytes(_ bytes: NSData, _ password: String?) {
    let generation = beginLoad()
    let pointer = bytes.bytes
    let length = bytes.length
    Self.loadQueue.async { [weak self] in
      var document: NSCPdfDocument?
      var failure: Error?
      do {
        document = try NSCPdf.instance.openBytes(pointer, length, password)
      } catch {
        failure = error
      }
      DispatchQueue.main.async {
        withExtendedLifetime(bytes) { self?.finishLoad(generation, document, failure) }
      }
    }
  }

  public func loadFromPath(_ path: String, _ password: String?) {
    let generation = beginLoad()
    let cleanPath = path.hasPrefix("file://") ? (URL(string: path)?.path ?? String(path.dropFirst(7))) : path
    Self.loadQueue.async { [weak self] in
      var document: NSCPdfDocument?
      var failure: Error?
      do {
        document = try NSCPdf.instance.open(cleanPath, password)
      } catch {
        failure = error
      }
      DispatchQueue.main.async {
        self?.finishLoad(generation, document, failure)
      }
    }
  }

  /// Downloads to a temporary file and opens it from disk, so the file is never held in memory.
  public func loadFromUrl(_ url: String, _ password: String?) {
    guard let remote = URL(string: url) else {
      cancelLoad()
      onError?(Self.error(1003, "Invalid URL: \(url)"))
      return
    }
    if remote.isFileURL {
      loadFromPath(remote.path, password)
      return
    }
    let generation = beginLoad()
    downloadTask = NSCPdfDownloader.shared.download(remote, progress: { [weak self] loaded, total in
      DispatchQueue.main.async {
        guard let self = self, generation == self.loadGeneration else { return }
        self.onLoadProgress?(loaded, total)
      }
    }, completion: { [weak self] file, error in
      guard let file = file else {
        DispatchQueue.main.async {
          if (error as NSError?)?.code == NSURLErrorCancelled { return }
          self?.finishLoad(generation, nil, error)
        }
        return
      }
      guard self != nil else {
        try? FileManager.default.removeItem(at: file)
        return
      }
      NSCPdfScrollView.loadQueue.async {
        var document: NSCPdfDocument?
        var failure: Error?
        do {
          let opened = try NSCPdf.instance.open(file.path, password)
          opened.ownedFile = file
          document = opened
        } catch {
          try? FileManager.default.removeItem(at: file)
          failure = error
        }
        DispatchQueue.main.async {
          self?.finishLoad(generation, document, failure)
        }
      }
    })
  }

  private var isVertical: Bool {
    return scrollDirection == .vertical
  }

  private func documentChanged() {
    resetInteraction()
    renderer.reset(document: document)
    recycleAll()
    pdfSizes.removeAll()
    pageFrames.removeAll()
    if let document = document {
      let count = document.count
      if count > 0 {
        let info = NSMutableData(length: count * 12)!
        document.pageInfo(info)
        let bytes = info.bytes
        pdfSizes.reserveCapacity(count)
        for i in 0..<count {
          let w = bytes.load(fromByteOffset: i * 12 + 4, as: Float.self)
          let h = bytes.load(fromByteOffset: i * 12 + 8, as: Float.self)
          pdfSizes.append(CGSize(width: CGFloat(max(w, 1)), height: CGFloat(max(h, 1))))
        }
      }
    }
    setZoomScale(1, animated: false)
    relayout(preservePosition: false)
    let start = CGPoint(x: -contentInset.left, y: -contentInset.top)
    setContentOffset(start, animated: false)
    let page = pdfSizes.isEmpty ? 0 : 1
    if page != _currentPage {
      _currentPage = page
      onPageChange?(page)
    }
    updateVisiblePages(force: true)
    notifyZoomIfChanged()
  }

  public override func layoutSubviews() {
    super.layoutSubviews()
    if bounds.size != layoutSize {
      relayout(preservePosition: true)
    }
  }

  private func relayout(preservePosition: Bool) {
    let size = bounds.size
    guard size.width > 0, size.height > 0 else { return }
    layoutSize = size

    let anchorPage = max(0, _currentPage - 1)
    var anchorFraction: CGFloat = 0
    if preservePosition, anchorPage < pageFrames.count {
      let frame = pageFrames[anchorPage]
      let start = mainStart(frame) * zoomScale
      let extent = max(1, mainExtent(frame) * zoomScale)
      anchorFraction = (mainOffset - start) / extent
    }

    let vertical = isVertical
    let spacing = max(0, pageSpacing)
    let availableWidth = max(1, size.width - spacing * 2)
    let availableHeight = max(1, size.height - spacing * 2)
    let fitPage = fitMode == .page

    pageFrames.removeAll(keepingCapacity: true)
    pageFrames.reserveCapacity(pdfSizes.count)
    var position = spacing
    var maxCross: CGFloat = 0
    for pdfSize in pdfSizes {
      let scale = fitPage ? min(availableWidth / pdfSize.width, availableHeight / pdfSize.height) : availableWidth / pdfSize.width
      let w = pdfSize.width * scale
      let h = pdfSize.height * scale
      if vertical {
        pageFrames.append(CGRect(x: 0, y: position, width: w, height: h))
        position += h + spacing
        maxCross = max(maxCross, w)
      } else {
        pageFrames.append(CGRect(x: position, y: 0, width: w, height: h))
        position += w + spacing
        maxCross = max(maxCross, h)
      }
    }

    let documentSize: CGSize
    if pdfSizes.isEmpty {
      documentSize = size
    } else if vertical {
      let cross = max(size.width, maxCross + spacing * 2)
      for i in pageFrames.indices {
        pageFrames[i].origin.x = (cross - pageFrames[i].width) / 2
      }
      documentSize = CGSize(width: cross, height: position)
    } else {
      let cross = max(size.height, maxCross + spacing * 2)
      for i in pageFrames.indices {
        pageFrames[i].origin.y = (cross - pageFrames[i].height) / 2
      }
      documentSize = CGSize(width: position, height: cross)
    }

    let zoom = zoomScale
    documentView.bounds = CGRect(origin: .zero, size: documentSize)
    documentView.center = CGPoint(x: documentSize.width * zoom / 2, y: documentSize.height * zoom / 2)
    contentSize = CGSize(width: documentSize.width * zoom, height: documentSize.height * zoom)
    updateCentering()

    if preservePosition, anchorPage < pageFrames.count {
      let frame = pageFrames[anchorPage]
      let target = mainStart(frame) * zoom + anchorFraction * mainExtent(frame) * zoom
      setMainOffset(clampMainOffset(target))
    } else {
      setContentOffset(clampedOffset(contentOffset), animated: false)
    }

    for view in activeViews {
      let page = view.displayedPage
      if let document = document, page >= 0, page < pageFrames.count {
        view.configure(document: document, pageIndex: page, frame: pageFrames[page], pdfWidth: pdfSizes[page].width, preview: renderer.preview(for: page))
        applyOverlays(view)
      }
    }
    updateVisiblePages(force: true)
    updateCurrentPage()
    updateHandles()
  }

  func updateCentering() {
    let insetX = max(0, (bounds.width - contentSize.width) / 2)
    let insetY = max(0, (bounds.height - contentSize.height) / 2)
    let insets = UIEdgeInsets(top: insetY, left: insetX, bottom: insetY, right: insetX)
    if contentInset != insets {
      contentInset = insets
    }
  }

  @inline(__always) func mainStart(_ rect: CGRect) -> CGFloat {
    return isVertical ? rect.minY : rect.minX
  }

  @inline(__always) private func mainEnd(_ rect: CGRect) -> CGFloat {
    return isVertical ? rect.maxY : rect.maxX
  }

  @inline(__always) private func mainExtent(_ rect: CGRect) -> CGFloat {
    return isVertical ? rect.height : rect.width
  }

  var mainOffset: CGFloat {
    return isVertical ? contentOffset.y : contentOffset.x
  }

  var viewportExtent: CGFloat {
    return isVertical ? bounds.height : bounds.width
  }

  private func setMainOffset(_ value: CGFloat, animated: Bool = false) {
    let offset = isVertical ? CGPoint(x: contentOffset.x, y: value) : CGPoint(x: value, y: contentOffset.y)
    setContentOffset(offset, animated: animated)
  }

  private func clampMainOffset(_ value: CGFloat) -> CGFloat {
    if isVertical {
      let minimum = -contentInset.top
      let maximum = max(minimum, contentSize.height - bounds.height + contentInset.bottom)
      return min(max(value, minimum), maximum)
    }
    let minimum = -contentInset.left
    let maximum = max(minimum, contentSize.width - bounds.width + contentInset.right)
    return min(max(value, minimum), maximum)
  }

  func clampedOffset(_ offset: CGPoint) -> CGPoint {
    let minX = -contentInset.left
    let maxX = max(minX, contentSize.width - bounds.width + contentInset.right)
    let minY = -contentInset.top
    let maxY = max(minY, contentSize.height - bounds.height + contentInset.bottom)
    return CGPoint(x: min(max(offset.x, minX), maxX), y: min(max(offset.y, minY), maxY))
  }

  /// First page whose trailing edge is at or after `value` (document coordinates).
  func firstPage(endingAfter value: CGFloat) -> Int {
    var low = 0
    var high = pageFrames.count
    while low < high {
      let mid = (low + high) >> 1
      if mainEnd(pageFrames[mid]) < value {
        low = mid + 1
      } else {
        high = mid
      }
    }
    return low
  }

  /// Last page whose leading edge is at or before `value` (document coordinates).
  private func lastPage(startingBefore value: CGFloat) -> Int {
    var low = 0
    var high = pageFrames.count
    while low < high {
      let mid = (low + high) >> 1
      if mainStart(pageFrames[mid]) <= value {
        low = mid + 1
      } else {
        high = mid
      }
    }
    return low - 1
  }

  private func recycleAll() {
    for view in activeViews {
      view.prepareForReuse()
      view.releaseTiles()
      view.isHidden = true
      reusePool.append(view)
    }
    activeViews.removeAll(keepingCapacity: true)
    activeRange = 0..<0
  }

  private func dequeueView() -> NSCPdfPageView {
    if let view = reusePool.popLast() {
      return view
    }
    let view = NSCPdfPageView(frame: .zero)
    view.renderer = renderer
    view.backgroundColor = pageBackgroundColor
    view.maximumZoomScale = maximumZoomScale
    documentView.addSubview(view)
    return view
  }

  private func updateVisiblePages(force: Bool) {
    let count = pageFrames.count
    guard count > 0, let document = document else {
      if !activeViews.isEmpty { recycleAll() }
      return
    }
    let zoom = max(zoomScale, 0.0001)
    let start = mainOffset / zoom
    let end = (mainOffset + viewportExtent) / zoom
    let first = min(count - 1, firstPage(endingAfter: start))
    let last = max(first, min(count - 1, lastPage(startingBefore: end)))
    let range = max(0, first - 1)..<min(count, last + 2)
    if range == activeRange && !force { return }
    activeRange = range
    renderer.setWanted(range)

    var i = activeViews.count - 1
    while i >= 0 {
      let view = activeViews[i]
      if !range.contains(view.displayedPage) {
        activeViews.remove(at: i)
        view.prepareForReuse()
        view.isHidden = true
        reusePool.append(view)
      }
      i -= 1
    }

    for page in range {
      var shown = false
      for view in activeViews where view.displayedPage == page {
        shown = true
        break
      }
      if shown { continue }
      let view = dequeueView()
      let frame = pageFrames[page]
      let preview = renderer.preview(for: page)
      view.configure(document: document, pageIndex: page, frame: frame, pdfWidth: pdfSizes[page].width, preview: preview)
      applyOverlays(view)
      view.isHidden = false
      activeViews.append(view)
      if preview == nil {
        renderer.request(page: page, size: frame.size, pdfWidth: pdfSizes[page].width)
      }
    }
  }

  private func updateCurrentPage() {
    let count = pageFrames.count
    guard count > 0 else { return }
    let zoom = max(zoomScale, 0.0001)
    let start = mainOffset / zoom
    let end = (mainOffset + viewportExtent) / zoom
    let first = min(count - 1, firstPage(endingAfter: start))
    let last = max(first, min(count - 1, lastPage(startingBefore: end)))
    let maxOffset = clampMainOffset(.greatestFiniteMagnitude)
    let atEnd = maxOffset - clampMainOffset(-.greatestFiniteMagnitude) > 1 && mainOffset >= maxOffset - 1
    var best = first
    if atEnd {
      best = last
    } else {
      var bestVisible: CGFloat = -1
      for i in first...last {
        let frame = pageFrames[i]
        let visible = min(end, mainEnd(frame)) - max(start, mainStart(frame))
        if visible > bestVisible + 0.5 {
          bestVisible = visible
          best = i
        }
      }
    }
    let page = best + 1
    if page != _currentPage {
      _currentPage = page
      onPageChange?(page)
    }
  }

  private func snapOffset(for index: Int, alignEnd: Bool = false) -> CGFloat {
    let frame = pageFrames[index]
    let zoom = zoomScale
    let spacing = pageSpacing * zoom
    let extent = mainExtent(frame) * zoom
    if alignEnd {
      return mainEnd(frame) * zoom + spacing - viewportExtent
    }
    if extent <= viewportExtent {
      return (mainStart(frame) + mainExtent(frame) / 2) * zoom - viewportExtent / 2
    }
    return mainStart(frame) * zoom - spacing
  }

  /// Scrolls to a 1-based page.
  public func goToPage(_ page: Int, animated: Bool) {
    guard page >= 1, page <= pageFrames.count else { return }
    let index = page - 1
    let target: CGFloat
    if pageSnapping || fitMode == .page {
      target = snapOffset(for: index)
    } else {
      target = mainStart(pageFrames[index]) * zoomScale - pageSpacing * zoomScale
    }
    setMainOffset(clampMainOffset(target), animated: animated)
    if !animated && page != _currentPage {
      _currentPage = page
      onPageChange?(page)
    }
  }

  public func scrollToPage(_ page: Int, animated: Bool = true) {
    goToPage(page, animated: animated)
  }

  /// Zooms around the centre of the viewport.
  public func zoomTo(_ scale: CGFloat, animated: Bool) {
    let target = min(max(scale, minimumZoomScale), maximumZoomScale)
    guard abs(target - zoomScale) > 0.0001 else { return }
    let current = max(zoomScale, 0.0001)
    let center = CGPoint(
      x: (contentOffset.x + bounds.width / 2) / current,
      y: (contentOffset.y + bounds.height / 2) / current
    )
    let width = bounds.width / target
    let height = bounds.height / target
    zoom(to: CGRect(x: center.x - width / 2, y: center.y - height / 2, width: width, height: height), animated: animated)
    if !animated {
      notifyZoomIfChanged()
    }
  }

  private func notifyZoomIfChanged() {
    let zoom = zoomScale
    if abs(zoom - reportedZoom) > 0.0001 {
      reportedZoom = zoom
      onZoomChange?(zoom)
    }
  }

  private func trackScrollSpeed() {
    let now = CACurrentMediaTime()
    let offset = mainOffset
    let dt = now - lastScrollTime
    if dt > 0 && dt < 0.1 {
      let speed = abs(offset - lastScrollOffset) / CGFloat(dt)
      let viewport = max(1, viewportExtent)
      if !fastScrolling && speed > viewport * 2.5 {
        setFastScrolling(true)
      } else if fastScrolling && speed < viewport {
        setFastScrolling(false)
      }
    }
    lastScrollTime = now
    lastScrollOffset = offset
  }

  private func setFastScrolling(_ value: Bool) {
    guard value != fastScrolling else { return }
    fastScrolling = value
    renderer.isFastScrolling = value
    if value {
      if idleLink == nil {
        let link = CADisplayLink(target: NSCPdfWeakTarget(self), selector: #selector(NSCPdfWeakTarget.tick))
        link.add(to: .main, forMode: .common)
        idleLink = link
      }
      idleLink?.isPaused = false
    } else {
      idleLink?.isPaused = true
      for view in activeViews {
        view.refreshTilesIfNeeded()
      }
    }
  }

  fileprivate func idleTick() {
    if CACurrentMediaTime() - lastScrollTime > 0.1 {
      setFastScrolling(false)
    }
  }

  public func scrollViewDidScroll(_ scrollView: UIScrollView) {
    trackScrollSpeed()
    updateVisiblePages(force: false)
    updateCurrentPage()
  }

  public func scrollViewWillBeginDragging(_ scrollView: UIScrollView) {
    if !isUserScrolling {
      isUserScrolling = true
      onScrollStateChange?(true)
    }
  }

  public func scrollViewWillEndDragging(_ scrollView: UIScrollView, withVelocity velocity: CGPoint, targetContentOffset: UnsafeMutablePointer<CGPoint>) {
    guard pageSnapping, !pageFrames.isEmpty else { return }
    let zoom = max(zoomScale, 0.0001)
    let vertical = isVertical
    let v = vertical ? velocity.y : velocity.x
    let proposed = vertical ? targetContentOffset.pointee.y : targetContentOffset.pointee.x
    let viewport = viewportExtent
    let count = pageFrames.count
    let index = min(count - 1, firstPage(endingAfter: (mainOffset + viewport / 2) / zoom))
    let frame = pageFrames[index]
    let start = mainStart(frame) * zoom
    let end = mainEnd(frame) * zoom
    let spacing = pageSpacing * zoom
    var target: CGFloat

    if end - start > viewport + 1 {
      if proposed < start - spacing && v < 0 && index > 0 {
        target = snapOffset(for: index - 1, alignEnd: mainExtent(pageFrames[index - 1]) * zoom > viewport)
      } else if proposed + viewport > end + spacing && v > 0 && index < count - 1 {
        target = snapOffset(for: index + 1)
      } else {
        target = min(max(proposed, start - spacing), end + spacing - viewport)
      }
    } else {
      var page = index
      if v > 0.2 {
        page = index + 1
      } else if v < -0.2 {
        page = index - 1
      } else {
        page = min(count - 1, firstPage(endingAfter: (proposed + viewport / 2) / zoom))
      }
      page = min(max(page, 0), count - 1)
      target = snapOffset(for: page)
    }

    target = clampMainOffset(target)
    if vertical {
      targetContentOffset.pointee.y = target
    } else {
      targetContentOffset.pointee.x = target
    }
  }

  public func scrollViewDidEndDragging(_ scrollView: UIScrollView, willDecelerate decelerate: Bool) {
    if !decelerate {
      scrollingEnded()
    }
  }

  public func scrollViewDidEndDecelerating(_ scrollView: UIScrollView) {
    scrollingEnded()
  }

  public func scrollViewDidEndScrollingAnimation(_ scrollView: UIScrollView) {
    scrollingEnded()
    notifyZoomIfChanged()
  }

  private func scrollingEnded() {
    setFastScrolling(false)
    if isUserScrolling {
      isUserScrolling = false
      onScrollStateChange?(false)
    }
  }

  public func viewForZooming(in scrollView: UIScrollView) -> UIView? {
    return documentView
  }

  public func scrollViewDidZoom(_ scrollView: UIScrollView) {
    updateCentering()
    updateVisiblePages(force: false)
    updateHandles()
  }

  public func scrollViewDidEndZooming(_ scrollView: UIScrollView, with view: UIView?, atScale scale: CGFloat) {
    updateHandles()
    updateCentering()
    updateVisiblePages(force: false)
    notifyZoomIfChanged()
  }
}

/// Breaks the retain cycle between a display link and its target.
private final class NSCPdfWeakTarget: NSObject {
  weak var owner: NSCPdfScrollView?

  init(_ owner: NSCPdfScrollView) {
    self.owner = owner
  }

  @objc func tick() {
    owner?.idleTick()
  }
}
