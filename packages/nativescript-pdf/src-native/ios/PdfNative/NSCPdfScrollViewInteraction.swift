import UIKit

struct NSCPdfMatch {
  let page: Int
  let start: Int
  let length: Int
  /// View-space points.
  let rects: [CGRect]
}

final class NSCPdfSelectionHandle: UIView {
  let isStart: Bool
  private let bar = UIView()
  private let knob = UIView()
  let pan = UIPanGestureRecognizer()
  /// Height of the selection line the handle is attached to, in scroll view points.
  var lineHeight: CGFloat = 16 {
    didSet { setNeedsLayout() }
  }

  init(start: Bool) {
    isStart = start
    super.init(frame: CGRect(x: 0, y: 0, width: 44, height: 44))
    isHidden = true
    backgroundColor = .clear
    addSubview(bar)
    addSubview(knob)
    knob.layer.cornerRadius = 5
    addGestureRecognizer(pan)
    tint(UIColor(red: 0, green: 0.48, blue: 1, alpha: 1))
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  func tint(_ color: UIColor) {
    bar.backgroundColor = color
    knob.backgroundColor = color
  }

  /// Anchors the handle bar to a line rect in the superview's coordinates.
  func place(_ line: CGRect) {
    lineHeight = line.height
    let height = line.height + 10
    frame = CGRect(x: (isStart ? line.minX : line.maxX) - 22, y: line.minY - (isStart ? 10 : 0), width: 44, height: max(44, height))
    setNeedsLayout()
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let center = bounds.midX
    if isStart {
      knob.frame = CGRect(x: center - 5, y: 0, width: 10, height: 10)
      bar.frame = CGRect(x: center - 1, y: 10, width: 2, height: lineHeight)
    } else {
      bar.frame = CGRect(x: center - 1, y: 0, width: 2, height: lineHeight)
      knob.frame = CGRect(x: center - 5, y: lineHeight, width: 10, height: 10)
    }
  }
}

@available(iOS 16.0, *)
private final class NSCPdfEditMenuDelegate: NSObject, UIEditMenuInteractionDelegate {
  func editMenuInteraction(_ interaction: UIEditMenuInteraction, menuFor configuration: UIEditMenuConfiguration, suggestedActions: [UIMenuElement]) -> UIMenu? {
    return UIMenu(children: suggestedActions)
  }
}

/// Keeps view-level gestures off the selection handles.
final class NSCPdfGestureFilter: NSObject, UIGestureRecognizerDelegate {
  weak var owner: NSCPdfScrollView?

  func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
    guard let owner = owner, let view = touch.view else { return true }
    return view !== owner.startHandle && view !== owner.endHandle
  }

  /// Single taps wait for a double tap only while double-tap zoom is on.
  func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldRequireFailureOf otherGestureRecognizer: UIGestureRecognizer) -> Bool {
    guard let owner = owner else { return false }
    return gestureRecognizer === owner.tapRecognizer && otherGestureRecognizer === owner.doubleTapRecognizer && owner.doubleTapZoomEnabled
  }
}

extension NSCPdfScrollView {

  func setupInteraction() {
    gestureFilter.owner = self
    tapRecognizer.addTarget(self, action: #selector(handleTap(_:)))
    tapRecognizer.delegate = gestureFilter
    addGestureRecognizer(tapRecognizer)

    doubleTapRecognizer.numberOfTapsRequired = 2
    doubleTapRecognizer.addTarget(self, action: #selector(handleDoubleTap(_:)))
    doubleTapRecognizer.delegate = gestureFilter
    addGestureRecognizer(doubleTapRecognizer)

    longPressRecognizer.addTarget(self, action: #selector(handleLongPress(_:)))
    longPressRecognizer.minimumPressDuration = 0.4
    longPressRecognizer.delegate = gestureFilter
    addGestureRecognizer(longPressRecognizer)

    for handle in [startHandle, endHandle] {
      handle.pan.addTarget(self, action: #selector(handleDrag(_:)))
      panGestureRecognizer.require(toFail: handle.pan)
      addSubview(handle)
    }

    if #available(iOS 16.0, *) {
      let delegate = NSCPdfEditMenuDelegate()
      let interaction = UIEditMenuInteraction(delegate: delegate)
      addInteraction(interaction)
      editMenu = [interaction, delegate] as NSArray
    }
  }

  func resetInteraction() {
    cancelSearch()
    clearSearch()
    clearSelection()
  }

  struct PageHit {
    let page: Int
    /// View-space points.
    let point: CGPoint
    /// View-space points per document view point.
    let scale: CGFloat
  }

  func pageHit(_ location: CGPoint, clampTo page: Int? = nil) -> PageHit? {
    let count = pageFrames.count
    guard count > 0 else { return nil }
    var index: Int
    if let page = page {
      index = page
    } else {
      let along = isVerticalLayout ? location.y : location.x
      index = min(count - 1, firstPage(endingAfter: along))
      guard pageFrames[index].contains(location) else { return nil }
    }
    guard index >= 0, index < count else { return nil }
    let frame = pageFrames[index]
    let scale = pdfSizes[index].width / max(frame.width, 1)
    let x = min(max(location.x, frame.minX), frame.maxX)
    let y = min(max(location.y, frame.minY), frame.maxY)
    return PageHit(page: index, point: CGPoint(x: (x - frame.minX) * scale, y: (y - frame.minY) * scale), scale: scale)
  }

  var isVerticalLayout: Bool {
    return scrollDirection == .vertical
  }

  @objc func handleTap(_ recognizer: UITapGestureRecognizer) {
    guard recognizer.state == .ended else { return }
    if selectionPage >= 0 {
      clearSelection()
      return
    }
    guard linksEnabled, let document = document, onLinkTap != nil,
          let hit = pageHit(recognizer.location(in: documentView)) else { return }
    if let json = document.linkAt(hit.page, Float(hit.point.x), Float(hit.point.y)) {
      onLinkTap?(json)
    }
  }

  @objc func handleDoubleTap(_ recognizer: UITapGestureRecognizer) {
    guard recognizer.state == .ended, doubleTapZoomEnabled, !pageFrames.isEmpty else { return }
    let minimum = minimumZoomScale
    let target = zoomScale > minimum * 1.5 ? minimum : min(maximumZoomScale, max(minimum, 2.5))
    let center = recognizer.location(in: documentView)
    let width = bounds.width / target
    let height = bounds.height / target
    zoom(to: CGRect(x: center.x - width / 2, y: center.y - height / 2, width: width, height: height), animated: true)
  }

  @objc func handleLongPress(_ recognizer: UILongPressGestureRecognizer) {
    guard textSelectionEnabled, let document = document else { return }
    switch recognizer.state {
    case .began:
      guard let hit = pageHit(recognizer.location(in: documentView)) else { return }
      let tolerance = 6 * hit.scale / max(zoomScale, 0.01)
      let char = document.charIndex(hit.page, hit.point, tolerance: tolerance)
      guard char >= 0 else { return }
      let range = document.wordRange(hit.page, char) ?? NSRange(location: char, length: 1)
      panGestureRecognizer.isEnabled = false
      panGestureRecognizer.isEnabled = true
      setSelection(page: hit.page, start: range.location, end: range.location + max(1, range.length))
    case .ended:
      showMenu()
    case .cancelled, .failed:
      if selectionPage >= 0 { showMenu() }
    default:
      break
    }
  }

  @objc func handleDrag(_ recognizer: UIPanGestureRecognizer) {
    guard selectionPage >= 0, let document = document, let handle = recognizer.view as? NSCPdfSelectionHandle else { return }
    switch recognizer.state {
    case .began:
      hideMenu()
    case .changed:
      var location = recognizer.location(in: documentView)
      let lineOffset = handle.lineHeight / 2 / max(zoomScale, 0.01)
      location.y += handle.isStart ? lineOffset : -lineOffset
      guard let hit = pageHit(location, clampTo: selectionPage) else { return }
      let tolerance = 24 * hit.scale / max(zoomScale, 0.01)
      let char = document.charIndex(hit.page, hit.point, tolerance: tolerance)
      guard char >= 0 else { return }
      if handle.isStart {
        setSelection(page: selectionPage, start: min(char, selectionEnd - 1), end: selectionEnd)
      } else {
        setSelection(page: selectionPage, start: selectionStart, end: max(char + 1, selectionStart + 1))
      }
    case .ended, .cancelled:
      showMenu()
    default:
      break
    }
  }

  func setSelection(page: Int, start: Int, end: Int) {
    guard let document = document else { return }
    if page == selectionPage && start == selectionStart && end == selectionEnd { return }
    let previous = selectionPage
    selectionPage = page
    selectionStart = start
    selectionEnd = end
    document.textRects(page, start, end - start, into: &selectionRects)
    if previous >= 0 && previous != page {
      for view in activeViews where view.displayedPage == previous {
        view.setOverlay(view.selectionLayer, path: nil)
      }
    }
    for view in activeViews where view.displayedPage == page {
      applySelection(view)
    }
    updateHandles()
    notifySelection()
  }

  public func clearSelection() {
    guard selectionPage >= 0 else { return }
    let page = selectionPage
    selectionPage = -1
    selectionStart = 0
    selectionEnd = 0
    selectionRects.removeAll(keepingCapacity: true)
    for view in activeViews where view.displayedPage == page {
      view.setOverlay(view.selectionLayer, path: nil)
    }
    startHandle.isHidden = true
    endHandle.isHidden = true
    hideMenu()
    if isFirstResponder { resignFirstResponder() }
    notifySelection()
  }

  public var selectedText: String {
    guard selectionPage >= 0, let document = document else { return "" }
    return document.textRange(selectionPage, selectionStart, selectionEnd - selectionStart) ?? ""
  }

  public var selectedPage: Int {
    return selectionPage
  }

  public func selectionRectsData() -> NSData {
    var values: [Float] = []
    values.reserveCapacity(selectionRects.count * 4)
    for rect in selectionRects {
      values.append(Float(rect.minX))
      values.append(Float(rect.minY))
      values.append(Float(rect.width))
      values.append(Float(rect.height))
    }
    return values.withUnsafeBufferPointer { NSData(bytes: $0.baseAddress, length: $0.count * 4) }
  }

  private func notifySelection() {
    guard let callback = onSelectionChanged else { return }
    callback(selectionPage, selectedText, selectionRectsData())
  }

  /// Selection line rect in this scroll view's coordinates.
  private func lineRect(_ rect: CGRect, page: Int) -> CGRect {
    let frame = pageFrames[page]
    let scale = frame.width / max(pdfSizes[page].width, 1)
    let local = CGRect(x: frame.minX + rect.minX * scale, y: frame.minY + rect.minY * scale, width: rect.width * scale, height: rect.height * scale)
    return documentView.convert(local, to: self)
  }

  func updateHandles() {
    guard selectionPage >= 0, selectionPage < pageFrames.count, let first = selectionRects.first, let last = selectionRects.last else {
      startHandle.isHidden = true
      endHandle.isHidden = true
      return
    }
    startHandle.place(lineRect(first, page: selectionPage))
    endHandle.place(lineRect(last, page: selectionPage))
    startHandle.isHidden = false
    endHandle.isHidden = false
    bringSubviewToFront(startHandle)
    bringSubviewToFront(endHandle)
  }

  private func selectionBounds() -> CGRect {
    var bounds = CGRect.null
    for rect in selectionRects {
      bounds = bounds.union(lineRect(rect, page: selectionPage))
    }
    return bounds
  }

  func showMenu() {
    guard copyEnabled, selectionPage >= 0, !selectionRects.isEmpty else { return }
    becomeFirstResponder()
    let target = selectionBounds()
    if #available(iOS 16.0, *) {
      if let interaction = (editMenu as? NSArray)?.firstObject as? UIEditMenuInteraction {
        let configuration = UIEditMenuConfiguration(identifier: nil, sourcePoint: CGPoint(x: target.midX, y: target.minY))
        interaction.presentEditMenu(with: configuration)
      }
    } else if #available(iOS 13.0, *) {
      UIMenuController.shared.showMenu(from: self, rect: target)
    }
  }

  func hideMenu() {
    if #available(iOS 16.0, *) {
      ((editMenu as? NSArray)?.firstObject as? UIEditMenuInteraction)?.dismissMenu()
    } else if #available(iOS 13.0, *) {
      UIMenuController.shared.hideMenu(from: self)
    }
  }

  private func path(_ rects: [CGRect], scale: CGFloat, into path: CGMutablePath) {
    for rect in rects {
      path.addRect(CGRect(x: rect.minX * scale, y: rect.minY * scale, width: rect.width * scale, height: rect.height * scale))
    }
  }

  private func applySelection(_ view: NSCPdfPageView) {
    let page = view.displayedPage
    guard page == selectionPage, page >= 0, page < pdfSizes.count, !selectionRects.isEmpty else {
      view.setOverlay(view.selectionLayer, path: nil)
      return
    }
    let selection = CGMutablePath()
    path(selectionRects, scale: view.bounds.width / max(pdfSizes[page].width, 1), into: selection)
    view.selectionLayer.fillColor = selectionColor.cgColor
    view.setOverlay(view.selectionLayer, path: selection)
  }

  private func applyHighlights(_ view: NSCPdfPageView) {
    let page = view.displayedPage
    guard searchHighlightsEnabled, page >= 0, page < pdfSizes.count, let indices = pageMatches[page], !indices.isEmpty else {
      view.setOverlay(view.highlightLayer, path: nil)
      view.setOverlay(view.currentLayer, path: nil)
      return
    }
    let scale = view.bounds.width / max(pdfSizes[page].width, 1)
    let highlights = CGMutablePath()
    var current: CGMutablePath?
    for index in indices {
      if index == matchIndex {
        let path = CGMutablePath()
        self.path(matches[index].rects, scale: scale, into: path)
        current = path
      } else {
        self.path(matches[index].rects, scale: scale, into: highlights)
      }
    }
    view.highlightLayer.fillColor = searchHighlightColor.cgColor
    view.currentLayer.fillColor = searchCurrentColor.cgColor
    view.setOverlay(view.highlightLayer, path: highlights.isEmpty ? nil : highlights)
    view.setOverlay(view.currentLayer, path: current)
  }

  func applyOverlays(_ view: NSCPdfPageView) {
    applyHighlights(view)
    applySelection(view)
  }

  func refreshOverlays() {
    for view in activeViews {
      applyOverlays(view)
    }
  }

  private func refreshHighlights(page: Int) {
    for view in activeViews where view.displayedPage == page {
      applyHighlights(view)
    }
  }

  /// Searches from 0-based `startPage` on a separate instance of the document's source when
  /// there is one, so pages parsed for the search are dropped with it.
  public func search(_ query: String, _ matchCase: Bool, _ wholeWord: Bool, _ startPage: Int) {
    cancelSearch()
    clearSearch()
    guard let document = document, !query.isEmpty else {
      onSearchFinished?(0, false)
      return
    }
    searchGeneration &+= 1
    let generation = searchGeneration
    searchedPages = 0
    searchPageTotal = pageCount
    lastProgress = 0
    searchTask = document.runSearch(on: nil, query, matchCase, wholeWord, startPage, onBatch: { [weak self] data in
      guard let self = self, generation == self.searchGeneration else { return }
      self.receive(data)
    }, onDone: { [weak self] completed in
      guard let self = self, generation == self.searchGeneration else { return }
      self.searchTask = nil
      self.onSearchProgress?(self.searchedPages, self.searchPageTotal, self.matches.count)
      self.onSearchFinished?(self.matches.count, !completed)
    }, open: { [weak document] in
      document?.openSourceCopy()
    })
  }

  private func receive(_ data: Data) {
    let firstNew = matches.count
    var touched: [Int] = []
    data.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
      let values = raw.bindMemory(to: Float.self)
      let count = values.count
      var offset = 0
      while offset + 3 <= count {
        let page = Int(values[offset])
        searchedPages = Int(values[offset + 1])
        let matchCount = Int(values[offset + 2])
        offset += 3
        if matchCount > 0 {
          touched.append(page)
          var indices = pageMatches[page] ?? []
          for _ in 0..<matchCount {
            guard offset + 3 <= count else { break }
            let start = Int(values[offset])
            let length = Int(values[offset + 1])
            let rectCount = Int(values[offset + 2])
            offset += 3
            var rects: [CGRect] = []
            rects.reserveCapacity(rectCount)
            for _ in 0..<rectCount where offset + 4 <= count {
              rects.append(CGRect(x: CGFloat(values[offset]), y: CGFloat(values[offset + 1]), width: CGFloat(values[offset + 2]), height: CGFloat(values[offset + 3])))
              offset += 4
            }
            indices.append(matches.count)
            matches.append(NSCPdfMatch(page: page, start: start, length: length, rects: rects))
          }
          pageMatches[page] = indices
        }
      }
    }
    for page in touched {
      refreshHighlights(page: page)
    }
    if matchIndex < 0 && matches.count > firstNew {
      selectMatch(firstNew, animated: true)
    }
    let now = CACurrentMediaTime()
    if now - lastProgress >= 0.1 {
      lastProgress = now
      onSearchProgress?(searchedPages, searchPageTotal, matches.count)
    }
  }

  public func cancelSearch() {
    guard let task = searchTask else { return }
    searchTask = nil
    task.cancel()
    searchGeneration &+= 1
    onSearchFinished?(matches.count, true)
  }

  public func clearSearch() {
    cancelSearch()
    let pages = Array(pageMatches.keys)
    let hadMatch = matchIndex >= 0
    matches.removeAll()
    pageMatches.removeAll()
    matchIndex = -1
    for page in pages {
      refreshHighlights(page: page)
    }
    if hadMatch {
      onSearchMatchChanged?(-1)
    }
  }

  public var searchMatchCount: Int {
    return matches.count
  }

  public var searchMatchIndex: Int {
    return matchIndex
  }

  public var isSearching: Bool {
    return searchTask != nil
  }

  private static func append(_ match: NSCPdfMatch, to values: inout [Float]) {
    values.append(Float(match.page))
    values.append(Float(match.start))
    values.append(Float(match.length))
    values.append(Float(match.rects.count))
    for rect in match.rects {
      values.append(Float(rect.minX))
      values.append(Float(rect.minY))
      values.append(Float(rect.width))
      values.append(Float(rect.height))
    }
  }

  /// Float32 `[page index, start, length, rect count, (x, y, width, height)...]` per match.
  public func searchMatchesData() -> NSData {
    var values: [Float] = []
    values.reserveCapacity(matches.count * 8)
    for match in matches {
      NSCPdfScrollView.append(match, to: &values)
    }
    return values.withUnsafeBufferPointer { NSData(bytes: $0.baseAddress, length: $0.count * 4) }
  }

  public func searchMatchData(_ index: Int) -> NSData? {
    guard index >= 0, index < matches.count else { return nil }
    var values: [Float] = []
    NSCPdfScrollView.append(matches[index], to: &values)
    return values.withUnsafeBufferPointer { NSData(bytes: $0.baseAddress, length: $0.count * 4) }
  }

  public func nextMatch(_ animated: Bool) {
    guard !matches.isEmpty else { return }
    selectMatch(matchIndex < 0 ? 0 : (matchIndex + 1) % matches.count, animated: animated)
  }

  public func previousMatch(_ animated: Bool) {
    guard !matches.isEmpty else { return }
    selectMatch(matchIndex <= 0 ? matches.count - 1 : matchIndex - 1, animated: animated)
  }

  func selectMatch(_ index: Int, animated: Bool) {
    guard index >= 0, index < matches.count else { return }
    let previous = matchIndex
    matchIndex = index
    if previous >= 0 && previous < matches.count && matches[previous].page != matches[index].page {
      refreshHighlights(page: matches[previous].page)
    }
    refreshHighlights(page: matches[index].page)
    reveal(matches[index], animated: animated)
    onSearchMatchChanged?(index)
  }

  private func reveal(_ match: NSCPdfMatch, animated: Bool) {
    guard match.page < pageFrames.count else { return }
    var bounds = CGRect.null
    for rect in match.rects {
      bounds = bounds.union(rect)
    }
    guard !bounds.isNull else { return }
    let frame = pageFrames[match.page]
    let scale = frame.width / max(pdfSizes[match.page].width, 1) * zoomScale
    let target = CGRect(x: (frame.minX + bounds.minX * frame.width / max(pdfSizes[match.page].width, 1)) * zoomScale,
                        y: (frame.minY + bounds.minY * frame.width / max(pdfSizes[match.page].width, 1)) * zoomScale,
                        width: bounds.width * scale, height: bounds.height * scale)
    let visible = CGRect(origin: contentOffset, size: self.bounds.size).insetBy(dx: 8, dy: 8)
    if visible.contains(target) { return }
    let offset = CGPoint(x: target.midX - self.bounds.width / 2, y: target.midY - self.bounds.height / 2)
    setContentOffset(clampedOffset(offset), animated: animated)
  }

  /// Scrolls so a view-space point of a 0-based page is at the top-left; NaN coordinates keep the
  /// page's leading edge.
  public func goTo(_ page: Int, _ x: CGFloat, _ y: CGFloat, _ animated: Bool) {
    guard page >= 0, page < pageFrames.count else { return }
    if x.isNaN && y.isNaN {
      goToPage(page + 1, animated: animated)
      return
    }
    let frame = pageFrames[page]
    let scale = frame.width / max(pdfSizes[page].width, 1)
    let zoom = zoomScale
    var offset = contentOffset
    if !y.isNaN {
      offset.y = (frame.minY + y * scale) * zoom
    } else if isVerticalLayout {
      offset.y = (frame.minY - pageSpacing) * zoom
    }
    if !x.isNaN {
      offset.x = (frame.minX + x * scale) * zoom
    } else if !isVerticalLayout {
      offset.x = (frame.minX - pageSpacing) * zoom
    }
    setContentOffset(clampedOffset(offset), animated: animated)
  }
}
