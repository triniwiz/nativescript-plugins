import UIKit

private let kindParagraph = NSCMarkdownKind.paragraph.rawValue
private let kindHeading = NSCMarkdownKind.heading.rawValue
private let kindCode = NSCMarkdownKind.code.rawValue
private let kindRule = NSCMarkdownKind.rule.rawValue
private let kindTable = NSCMarkdownKind.table.rawValue

private let flagTight = NSCMarkdownBlockFlags.tight.rawValue
private let flagFirstChunk = NSCMarkdownBlockFlags.firstChunk.rawValue
private let flagLastChunk = NSCMarkdownBlockFlags.lastChunk.rawValue

private let containerQuote = NSCMarkdownContainerKind.quote.rawValue
private let containerItem = NSCMarkdownContainerKind.listItem.rawValue
private let containerOrdered = NSCMarkdownContainerFlags.ordered.rawValue
private let containerFirst = NSCMarkdownContainerFlags.first.rawValue
private let containerTask = NSCMarkdownContainerFlags.task.rawValue
private let containerChecked = NSCMarkdownContainerFlags.checked.rawValue

private let reuseText = "text"
private let reuseCode = "code"
private let reuseRule = "rule"
private let reuseTable = "table"
private let reuseEmpty = "empty"

private let codeHeader: CGFloat = 32
private let codePad: CGFloat = 12
private let ruleHeight: CGFloat = 17
/// Blocks kept rendered beyond each edge of the viewport.
private let windowMargin = 40

@objcMembers
public final class NSCMarkdownView: UIView, UICollectionViewDataSource, UICollectionViewDelegate, NSCMarkdownThemeObserver {
  public private(set) var document: NSCMarkdownDocument

  public var theme: NSCMarkdownTheme {
    didSet {
      oldValue.observers.remove(self)
      theme.observers.add(self)
      themeChanged()
    }
  }

  /// While appending, stays pinned to the bottom when the user is at the bottom.
  public var followEnd = true

  public var selectable = false {
    didSet {
      if selectable != oldValue { rebindVisible(force: true) }
    }
  }

  /// When false the view is as tall as its content (see `sizeThatFits`).
  public var scrollEnabled = true {
    didSet {
      guard scrollEnabled != oldValue else { return }
      collection.isScrollEnabled = scrollEnabled
      collection.showsVerticalScrollIndicator = scrollEnabled
      updateWindow(pinned: false)
      invalidateIntrinsicContentSize()
      scheduleFlush()
    }
  }

  public var contentInset: UIEdgeInsets {
    get { collection.contentInset }
    set {
      collection.contentInset = newValue
      setNeedsLayout()
      invalidateIntrinsicContentSize()
    }
  }

  /// Return true when handled; otherwise the URL is opened with `UIApplication.open`.
  public var onLinkTap: ((String) -> Bool)?
  /// A tapped `@handle`, without the @.
  public var onMentionTap: ((String) -> Void)?

  let collection: UICollectionView
  private let layout = NSCMarkdownBlockLayout()
  private let sink = Sink()
  private let measurer = Measurer()
  private var laidOut: [(NSCMarkdownBlock, TextLayout)] = []
  private var laidOutHead = 0
  private let maxLaidOut = 400
  private var link: CADisplayLink?
  private var scheduled = false

  /// Item tops; the last entry is the content height.
  var tops: [CGFloat] = [0]
  var shown = 0
  private(set) var itemWidth: CGFloat = 0
  private var windowFirst = 0
  private var windowLast = 0
  private var loaded = false
  private var flushing = false
  private var lastTotal: CGFloat = -1

  public override init(frame: CGRect) {
    document = NSCMarkdownDocument(extensions: -1, flags: 0)
    theme = NSCMarkdownTheme()
    collection = UICollectionView(frame: CGRect(origin: .zero, size: frame.size), collectionViewLayout: layout)
    super.init(frame: frame)
    setup()
  }

  public required init?(coder: NSCoder) {
    document = NSCMarkdownDocument(extensions: -1, flags: 0)
    theme = NSCMarkdownTheme()
    collection = UICollectionView(frame: .zero, collectionViewLayout: layout)
    super.init(coder: coder)
    setup()
  }

  deinit {
    link?.invalidate()
  }

  private func setup() {
    layout.owner = self
    sink.owner = self
    theme.observers.add(self)
    collection.backgroundColor = .clear
    collection.contentInsetAdjustmentBehavior = .never
    collection.alwaysBounceVertical = true
    collection.dataSource = self
    collection.delegate = self
    collection.register(TextCell.self, forCellWithReuseIdentifier: reuseText)
    collection.register(CodeCell.self, forCellWithReuseIdentifier: reuseCode)
    collection.register(RuleCell.self, forCellWithReuseIdentifier: reuseRule)
    collection.register(TableCell.self, forCellWithReuseIdentifier: reuseTable)
    collection.register(BlockCell.self, forCellWithReuseIdentifier: reuseEmpty)
    addSubview(collection)
    document.setWindow(0, 0)
  }

  /// Replaces the document; `flags` may not include `flagUtf8`, since views render UTF-16 runs.
  public func configure(_ extensions: Int32, _ flags: Int32) {
    document = NSCMarkdownDocument(extensions: extensions, flags: flags & ~NSCMarkdownDocument.flagUtf8)
    windowFirst = 0
    windowLast = 0
    document.setWindow(0, 0)
    tops = [0]
    shown = 0
    collection.reloadData()
    invalidateIntrinsicContentSize()
  }

  public func setMarkdown(_ text: String, finished: Bool) {
    document.setText(text as NSString, finished: finished)
    scheduleFlush()
  }

  public func append(_ chunk: String) {
    document.append(chunk as NSString)
    scheduleFlush()
  }

  public func finish() {
    document.finish()
    scheduleFlush()
  }

  public func clear() {
    document.clear()
    scheduleFlush()
  }

  /// Total height of the blocks at the current width, without insets.
  public var contentHeight: CGFloat { tops.last ?? 0 }

  // MARK: Frames

  private func scheduleFlush() {
    if scheduled { return }
    scheduled = true
    if link == nil {
      let l = CADisplayLink(target: Tick(self), selector: #selector(Tick.fire))
      l.add(to: .main, forMode: .common)
      link = l
    }
    link?.isPaused = false
  }

  func tick() {
    link?.isPaused = true
    if scheduled { flushNow() }
  }

  /// Applies pending changes now instead of on the next frame.
  public func flushNow() {
    scheduled = false
    if flushing { return }
    flushing = true
    defer { flushing = false }
    let width = contentWidth
    if width != itemWidth {
      itemWidth = width
      sink.from = 0
    }
    let old = shown
    let pinned = followEnd && scrollEnabled && isAtEnd
    updateWindow(pinned: pinned)
    document.flush(sink)
    if updateWindow(pinned: pinned) { document.flush(sink) }
    apply(oldCount: old, pinned: pinned)
  }

  private func apply(oldCount: Int, pinned: Bool) {
    let blocks = document.blocks
    let n = blocks.count
    let reset = sink.reset
    let k = reset ? 0 : min(sink.structFrom, n, oldCount)
    var dirty = min(k, sink.from)
    let changed = sink.changed
    sink.clear()

    if sink.from == 0 {
      for cell in collection.visibleCells {
        guard let c = cell as? BlockCell, let ip = collection.indexPath(for: cell), ip.item < k, c.kind == reuseId(blocks[ip.item]) else { continue }
        bind(c, ip.item, blocks[ip.item])
      }
    }
    for i in changed where i < k {
      dirty = min(dirty, i)
      if let cell = collection.cellForItem(at: IndexPath(item: i, section: 0)) as? BlockCell {
        if cell.kind == reuseId(blocks[i]) {
          bind(cell, i, blocks[i])
        } else {
          sink.forceReload.append(i)
        }
      }
    }
    let anchor = pinned || !scrollEnabled ? nil : anchorItem()
    if dirty < n || n != tops.count - 1 {
      recompute(from: min(dirty, n), blocks, pinned: pinned)
    }
    if let a = anchor, a.index < k, a.index < n, dirty < a.index {
      let delta = tops[a.index] - a.top
      if delta != 0 {
        collection.contentOffset.y += delta
      }
    }
    let structural = reset || k < max(oldCount, n)
    let reload = sink.forceReload
    sink.forceReload.removeAll()
    if structural {
      if reset || !loaded || collection.window == nil || (oldCount - k) + (n - k) > 300 {
        shown = n
        collection.reloadData()
      } else {
        UIView.performWithoutAnimation {
          collection.performBatchUpdates({
            shown = n
            if oldCount > k { collection.deleteItems(at: (k..<oldCount).map { IndexPath(item: $0, section: 0) }) }
            if n > k { collection.insertItems(at: (k..<n).map { IndexPath(item: $0, section: 0) }) }
            if !reload.isEmpty { collection.reloadItems(at: reload.filter { $0 < k }.map { IndexPath(item: $0, section: 0) }) }
          })
        }
      }
    } else if !reload.isEmpty {
      UIView.performWithoutAnimation {
        collection.reloadItems(at: reload.map { IndexPath(item: $0, section: 0) })
      }
    } else if dirty < n || changed.count > 0 {
      layout.invalidateLayout()
    }
    if contentHeight != lastTotal {
      lastTotal = contentHeight
      if !scrollEnabled { invalidateIntrinsicContentSize() }
    }
    if pinned { scrollToEnd() }
  }

  /// Blocks starting past two screens below the viewport get estimates until they scroll near.
  private func recompute(from: Int, _ blocks: [NSCMarkdownBlock], pinned: Bool) {
    let n = blocks.count
    let s = min(from, tops.count - 1)
    let y0 = s == 0 ? 0 : tops[s]
    tops.removeSubrange(s...)
    tops.reserveCapacity(n + 1)
    let exactBelow = !scrollEnabled ? .greatestFiniteMagnitude : pinned ? -1 : viewportTop + screen * 2
    var y = y0
    var i = s
    while i < n {
      tops.append(y)
      y += height(i, blocks[i], exact: y < exactBelow)
      i += 1
    }
    tops.append(y)
    if scrollEnabled && pinned { measureTail(blocks) }
  }

  /// Measures the blocks filling the last two screens, which a pinned view shows.
  private func measureTail(_ blocks: [NSCMarkdownBlock]) {
    let n = min(blocks.count, tops.count - 1)
    var heights: [CGFloat] = []
    var covered: CGFloat = 0
    var i = n - 1
    while i >= 0 && covered < screen * 2 {
      let h = height(i, blocks[i])
      heights.append(h)
      covered += h
      i -= 1
    }
    var y = tops[i + 1]
    var k = i + 1
    for h in heights.reversed() {
      tops[k] = y
      y += h
      k += 1
    }
    tops[n] = y
  }

  private var viewportTop: CGFloat { collection.contentOffset.y + collection.adjustedContentInset.top }

  private var screen: CGFloat { collection.bounds.height > 0 ? collection.bounds.height : 1000 }

  private func isMeasured(_ b: NSCMarkdownBlock) -> Bool {
    b.content == nil || b.kind == kindRule || (b.measuredWidth == itemWidth && b.measuredRevision == b.revision && b.measuredTheme == theme.version)
  }

  /// Measures estimated blocks coming into view, keeping the item at the top in place.
  private func refine() {
    guard scrollEnabled, itemWidth > 0 else { return }
    let blocks = document.blocks
    let n = min(blocks.count, tops.count - 1)
    if n == 0 { return }
    let y = viewportTop
    var i = index(at: y - screen)
    let last = index(at: y + screen * 2)
    while i <= last && i < n && isMeasured(blocks[i]) { i += 1 }
    if i > last || i >= n { return }
    let anchor = anchorItem()
    var shift: CGFloat = 0
    while i <= last && i < n {
      let old = tops[i + 1] - tops[i]
      tops[i] += shift
      if !isMeasured(blocks[i]) { shift += height(i, blocks[i]) - old }
      i += 1
    }
    if shift == 0 { return }
    while i <= n {
      tops[i] += shift
      i += 1
    }
    if let a = anchor, a.index < n {
      let delta = tops[a.index] - a.top
      if delta != 0 { collection.contentOffset.y += delta }
    }
    layout.invalidateLayout()
  }

  private var isAtEnd: Bool {
    let inset = collection.adjustedContentInset
    let visible = collection.bounds.height - inset.top - inset.bottom
    return contentHeight <= visible + 1 || collection.contentOffset.y + inset.top + visible >= contentHeight - 4
  }

  private func scrollToEnd() {
    let inset = collection.adjustedContentInset
    let y = max(-inset.top, contentHeight + inset.bottom - collection.bounds.height)
    if collection.contentOffset.y != y {
      collection.contentOffset = CGPoint(x: collection.contentOffset.x, y: y)
    }
  }

  private func anchorItem() -> (index: Int, top: CGFloat)? {
    let n = tops.count - 1
    if n <= 0 { return nil }
    let i = index(at: collection.contentOffset.y + collection.adjustedContentInset.top)
    return i < n ? (i, tops[i]) : nil
  }

  /// Item containing `y`, clamped to the item range.
  func index(at y: CGFloat) -> Int {
    let n = tops.count - 1
    if n <= 0 { return 0 }
    var lo = 0
    var hi = n - 1
    while lo < hi {
      let mid = (lo + hi + 1) >> 1
      if tops[mid] <= y { lo = mid } else { hi = mid - 1 }
    }
    return lo
  }

  // MARK: Window

  /// Moves the document's window around the viewport; returns true when it changed.
  @discardableResult
  private func updateWindow(pinned: Bool) -> Bool {
    let n = document.length
    var first = 0
    var last = -1
    if scrollEnabled {
      let h = collection.bounds.height
      let y = collection.contentOffset.y + collection.adjustedContentInset.top
      var a = 0
      var b = 30
      if h > 0 && tops.count > 1 {
        a = index(at: y)
        b = index(at: y + h) + 1
      }
      let quarter = windowMargin / 4
      if pinned {
        first = max(0, n - max(b - a, 30) - windowMargin)
        if windowLast == -1 && first >= windowFirst && first - windowFirst < windowMargin / 2 { return false }
      } else {
        let covers = windowFirst <= max(0, a - quarter) && (windowLast == -1 || windowLast >= min(n, b + quarter))
        let tight = windowFirst >= a - 2 * windowMargin && (windowLast == -1 ? n - b <= 2 * windowMargin : windowLast <= b + 2 * windowMargin)
        if covers && tight { return false }
        first = max(0, a - windowMargin)
        last = b + windowMargin
      }
    }
    if first == windowFirst && last == windowLast { return false }
    windowFirst = first
    windowLast = last
    document.setWindow(Int32(first), Int32(last))
    return true
  }

  // MARK: Heights

  private var contentWidth: CGFloat {
    let inset = collection.contentInset
    return max(0, bounds.width - inset.left - inset.right)
  }

  func gap(_ i: Int, _ b: NSCMarkdownBlock) -> CGFloat {
    if i == 0 { return 0 }
    if (b.kind == kindCode || b.kind == kindTable) && b.flags & flagFirstChunk == 0 { return 0 }
    if b.flags & flagTight != 0 && b.containers.count >= 2 {
      return (theme.blockSpacing * 0.33).rounded()
    }
    return theme.blockSpacing
  }

  func lead(_ b: NSCMarkdownBlock) -> CGFloat {
    let c = b.containers
    var x: CGFloat = 0
    var i = 0
    while i + 1 < c.count {
      x += c[i] & 0xFF == containerItem ? theme.indent : (theme.indent * 0.75).rounded()
      i += 2
    }
    return x
  }

  private func height(_ i: Int, _ b: NSCMarkdownBlock, exact: Bool = true) -> CGFloat {
    let g = gap(i, b)
    if b.kind == kindRule { return g + ruleHeight }
    guard b.content != nil, itemWidth > 0 else { return g + estimate(b) }
    if b.measuredWidth == itemWidth && b.measuredRevision == b.revision && b.measuredTheme == theme.version {
      return g + b.measuredHeight
    }
    if scrollEnabled && (i < windowFirst || (windowLast >= 0 && i >= windowLast)) && b.measuredWidth > 0 {
      return g + b.measuredHeight
    }
    if !exact { return g + (b.measuredWidth > 0 ? b.measuredHeight : estimate(b)) }
    return g + measure(b, width: itemWidth)
  }

  private func estimate(_ b: NSCMarkdownBlock) -> CGFloat {
    let line = theme.font.lineHeight
    let lines = CGFloat(max(b.lines, 1))
    switch b.kind {
    case kindCode:
      let mono = theme.font(level: 0, traits: NSCMarkdownTheme.mono).lineHeight
      return lines * mono + (b.flags & flagFirstChunk != 0 ? codeHeader : 0) + (b.flags & flagLastChunk != 0 ? codePad : 0)
    case kindHeading:
      return theme.font(level: Int(max(1, min(6, b.level))), traits: NSCMarkdownTheme.bold).lineHeight * lines
    case kindTable:
      return lines * (line + 16)
    default:
      return lines * line
    }
  }

  /// Measures and caches the content height of `b` at `width`.
  @discardableResult
  func measure(_ b: NSCMarkdownBlock, width: CGFloat) -> CGFloat {
    let w = max(1, width - lead(b))
    var h: CGFloat
    switch b.kind {
    case kindCode:
      let s = NSCMarkdownSpans.render(b, theme: theme)
      let size = measurer.size(s, width: .greatestFiniteMagnitude)
      b.layout = CodeMetrics(width: size.width)
      h = size.height + codeInsets(b).top + codeInsets(b).bottom
    case kindTable:
      let t = TableLayout(b, theme: theme, width: w)
      b.layout = t
      h = t.size.height
    case kindRule:
      h = ruleHeight
    default:
      h = width == itemWidth ? textLayout(b, width: w).height : measurer.size(NSCMarkdownSpans.render(b, theme: theme), width: w).height
    }
    h = ceil(h)
    store(b, h, width: width)
    return h
  }

  /// The block's laid-out text at `width`, kept on the block so cells draw it without laying it out again.
  func textLayout(_ b: NSCMarkdownBlock, width: CGFloat) -> TextLayout {
    let t: TextLayout
    if let cached = b.layout as? TextLayout {
      t = cached
    } else {
      t = TextLayout()
      b.layout = t
      laidOut.append((b, t))
      if laidOut.count - laidOutHead > maxLaidOut {
        let (old, layout) = laidOut[laidOutHead]
        if old.layout === layout { old.layout = nil }
        laidOutHead += 1
        if laidOutHead >= maxLaidOut {
          laidOut.removeFirst(laidOutHead)
          laidOutHead = 0
        }
      }
    }
    t.update(b, theme: theme, width: width)
    return t
  }

  func store(_ b: NSCMarkdownBlock, _ h: CGFloat, width: CGFloat) {
    b.measuredHeight = h
    b.measuredWidth = width
    b.measuredRevision = b.revision
    b.measuredTheme = theme.version
  }

  func codeInsets(_ b: NSCMarkdownBlock) -> UIEdgeInsets {
    UIEdgeInsets(
      top: b.flags & flagFirstChunk != 0 ? codeHeader : 0,
      left: codePad,
      bottom: b.flags & flagLastChunk != 0 ? codePad : 0,
      right: codePad
    )
  }

  // MARK: Sizing

  public override func layoutSubviews() {
    super.layoutSubviews()
    if collection.frame != bounds {
      collection.frame = bounds
    }
    if contentWidth != itemWidth {
      flushNow()
    }
  }

  public override var intrinsicContentSize: CGSize {
    if scrollEnabled { return CGSize(width: UIView.noIntrinsicMetric, height: UIView.noIntrinsicMetric) }
    let inset = collection.contentInset
    return CGSize(width: UIView.noIntrinsicMetric, height: ceil(contentHeight + inset.top + inset.bottom))
  }

  public override func sizeThatFits(_ size: CGSize) -> CGSize {
    if scheduled { flushNow() }
    let inset = collection.contentInset
    let width = size.width.isFinite && size.width > 0 ? size.width : bounds.width
    let w = max(0, width - inset.left - inset.right)
    var total: CGFloat
    if abs(w - itemWidth) < 0.5 {
      total = contentHeight
    } else {
      total = 0
      for (i, b) in document.blocks.enumerated() {
        let g = gap(i, b)
        if b.content == nil {
          total += g + estimate(b)
        } else if b.measuredWidth == w && b.measuredRevision == b.revision && b.measuredTheme == theme.version {
          total += g + b.measuredHeight
        } else {
          total += g + measure(b, width: w)
        }
      }
    }
    return CGSize(width: width, height: ceil(total + inset.top + inset.bottom))
  }

  // MARK: Theme

  func themeChanged() {
    for b in document.blocks {
      b.rendered = nil
      b.staleText = 0
      b.staleRuns = 0
      b.staleFrom = 0
      b.patchFrom = -1
    }
    sink.from = 0
    rebindVisible(force: true)
    scheduleFlush()
  }

  private func reveal(_ id: Int32, _ at: Int) {
    guard let b = document.blocks.first(where: { $0.id == id }) else { return }
    b.revealed.insert(at)
    b.rendered = nil
    b.staleText = 0
    b.staleRuns = 0
    b.staleFrom = 0
    b.patchFrom = -1
    b.revision += 1
    rebindVisible(force: true)
    if let c = b.content, let r = spoilerRange(c, at) {
      UIAccessibility.post(notification: .announcement, argument: c.text.substring(with: r))
    }
  }

  private func spoilerRange(_ c: NSCMarkdownContent, _ at: Int) -> NSRange? {
    let runs = c.runs
    var end = -1
    var i = 0
    while i < runs.count {
      if runs[i + 2] & NSCMarkdownStyle.spoiler.rawValue != 0 && (Int(runs[i]) == at || Int(runs[i]) == end) {
        end = Int(runs[i + 1])
      }
      i += 4
    }
    return end > at ? NSRange(location: at, length: end - at) : nil
  }

  private func rebindVisible(force: Bool) {
    let blocks = document.blocks
    for cell in collection.visibleCells {
      guard let c = cell as? BlockCell, let ip = collection.indexPath(for: cell), ip.item < blocks.count else { continue }
      if force { c.revision = -1 }
      bind(c, ip.item, blocks[ip.item])
    }
  }

  // MARK: Cells

  private func reuseId(_ b: NSCMarkdownBlock) -> String {
    if b.kind == kindRule { return reuseRule }
    guard b.content != nil else { return reuseEmpty }
    switch b.kind {
    case kindCode: return reuseCode
    case kindTable: return reuseTable
    default: return reuseText
    }
  }

  public func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int {
    loaded = true
    return shown
  }

  public func collectionView(_ collectionView: UICollectionView, cellForItemAt indexPath: IndexPath) -> UICollectionViewCell {
    let blocks = document.blocks
    let i = indexPath.item
    guard i < blocks.count else {
      return collectionView.dequeueReusableCell(withReuseIdentifier: reuseEmpty, for: indexPath)
    }
    let b = blocks[i]
    let id = reuseId(b)
    let cell = collectionView.dequeueReusableCell(withReuseIdentifier: id, for: indexPath) as! BlockCell
    cell.kind = id
    bind(cell, i, b)
    return cell
  }

  private func bind(_ cell: BlockCell, _ i: Int, _ b: NSCMarkdownBlock) {
    cell.owner = self
    let g = gap(i, b)
    let continued = i > 0 ? document.blocks[i - 1].containers : []
    cell.bind(b, gap: g, lead: lead(b), previous: continued, theme: theme)
  }

  public func scrollViewDidScroll(_ scrollView: UIScrollView) {
    if flushing { return }
    refine()
    if updateWindow(pinned: followEnd && isAtEnd) { scheduleFlush() }
  }

  // MARK: Links and copy

  /// The link under `point`, in this view's coordinates.
  public func link(at point: CGPoint) -> String? {
    let p = convert(point, to: collection)
    guard let ip = collection.indexPathForItem(at: p), let cell = collection.cellForItem(at: ip) else { return nil }
    switch cell {
    case let c as TextCell:
      return linkAt(c.manager, c.container, c.storage, collection.convert(p, to: c.surface))
    case let c as CodeCell:
      return linkAt(c.manager, c.container, c.storage, collection.convert(p, to: c.text))
    case let c as TableCell:
      return c.link(at: collection.convert(p, to: c.grid))
    default:
      return nil
    }
  }

  /// Opens the link under `point` as a tap would; returns false when there is none.
  @discardableResult
  public func tapLink(at point: CGPoint) -> Bool {
    guard let url = link(at: point) else { return false }
    open(url)
    return true
  }

  func open(_ url: String) {
    if url.hasPrefix(mentionScheme) {
      let handle = String(url.dropFirst(mentionScheme.count))
      onMentionTap?(handle.removingPercentEncoding ?? handle)
      return
    }
    if url.hasPrefix(spoilerScheme) {
      let parts = url.dropFirst(spoilerScheme.count).split(separator: ":")
      if parts.count == 2, let id = Int32(parts[0]), let at = Int(parts[1]) { reveal(id, at) }
      return
    }
    if onLinkTap?(url) == true { return }
    if let u = URL(string: url), u.scheme != nil {
      UIApplication.shared.open(u)
    }
  }

  /// The whole code block containing `block`, across chunks.
  func codeText(_ block: NSCMarkdownBlock) -> String {
    var blocks = document.blocks
    guard let at = blocks.firstIndex(where: { $0 === block }) else { return block.content?.text as String? ?? "" }
    var a = at
    while a > 0 && blocks[a].flags & flagFirstChunk == 0 { a -= 1 }
    var b = at
    while b < blocks.count - 1 && blocks[b].flags & flagLastChunk == 0 { b += 1 }
    if blocks[a...b].contains(where: { $0.content == nil }) {
      let f = min(a, windowFirst)
      let l = windowLast < 0 ? -1 : max(b + 1, windowLast)
      document.setWindow(Int32(f), Int32(l))
      windowFirst = f
      windowLast = l
      let old = shown
      document.flush(sink)
      apply(oldCount: old, pinned: false)
      blocks = document.blocks
    }
    var s = ""
    for i in a...min(b, blocks.count - 1) {
      if let t = blocks[i].content?.text { s += t as String }
    }
    if s.hasSuffix("\n") { s.removeLast() }
    return s
  }
}

private final class Tick: NSObject {
  weak var view: NSCMarkdownView?

  init(_ view: NSCMarkdownView) {
    self.view = view
  }

  @objc func fire(_ link: CADisplayLink) {
    if let v = view { v.tick() } else { link.invalidate() }
  }
}

private final class Sink: NSObject, NSCMarkdownOpsListener {
  weak var owner: NSCMarkdownView?
  var reset = false
  var structFrom = Int.max
  /// Height recompute starts here at the latest, for width and theme changes.
  var from = Int.max
  var changed: [Int] = []
  var forceReload: [Int] = []

  func clear() {
    reset = false
    structFrom = Int.max
    from = Int.max
    changed.removeAll(keepingCapacity: true)
  }

  func onReset() {
    reset = true
    structFrom = 0
  }

  func onInserted(_ at: Int, count: Int) {
    structFrom = min(structFrom, at)
  }

  func onRemoved(_ at: Int, count: Int) {
    structFrom = min(structFrom, at)
  }

  func onHeaderChanged(_ at: Int) {
    changed.append(at)
  }

  func onContent(_ at: Int) {
    changed.append(at)
  }

  func onAppended(_ at: Int, keep: Int) {
    changed.append(at)
  }
}

final class NSCMarkdownBlockLayout: UICollectionViewLayout {
  weak var owner: NSCMarkdownView?

  override var collectionViewContentSize: CGSize {
    guard let o = owner else { return .zero }
    return CGSize(width: o.itemWidth, height: o.contentHeight)
  }

  private func frame(_ o: NSCMarkdownView, _ i: Int) -> CGRect {
    CGRect(x: 0, y: o.tops[i], width: o.itemWidth, height: o.tops[i + 1] - o.tops[i])
  }

  override func layoutAttributesForElements(in rect: CGRect) -> [UICollectionViewLayoutAttributes]? {
    guard let o = owner else { return nil }
    let n = min(o.shown, o.tops.count - 1)
    if n == 0 { return [] }
    var out = [UICollectionViewLayoutAttributes]()
    var i = o.index(at: rect.minY)
    while i < n && o.tops[i] < rect.maxY {
      let a = UICollectionViewLayoutAttributes(forCellWith: IndexPath(item: i, section: 0))
      a.frame = frame(o, i)
      out.append(a)
      i += 1
    }
    return out
  }

  override func layoutAttributesForItem(at indexPath: IndexPath) -> UICollectionViewLayoutAttributes? {
    guard let o = owner, indexPath.item < o.tops.count - 1 else { return nil }
    let a = UICollectionViewLayoutAttributes(forCellWith: indexPath)
    a.frame = frame(o, indexPath.item)
    return a
  }

  override func initialLayoutAttributesForAppearingItem(at itemIndexPath: IndexPath) -> UICollectionViewLayoutAttributes? {
    layoutAttributesForItem(at: itemIndexPath)
  }

  override func finalLayoutAttributesForDisappearingItem(at itemIndexPath: IndexPath) -> UICollectionViewLayoutAttributes? {
    nil
  }

  override func shouldInvalidateLayout(forBoundsChange newBounds: CGRect) -> Bool {
    newBounds.width != collectionView?.bounds.width
  }
}

/// A block's text laid out at one width; appends patch it from `patchFrom` instead of starting over.
final class TextLayout {
  let storage: NSTextStorage
  let manager: NSLayoutManager
  let container: NSTextContainer
  private weak var block: NSCMarkdownBlock?
  private var revision = -1
  private var themeVersion = -1
  private var width: CGFloat = -1
  private(set) var height: CGFloat = 0
  /// Top and height of the first line.
  private(set) var firstLine: (top: CGFloat, height: CGFloat) = (0, 0)
  /// Mirrors tap targets to `.link` for a UITextView.
  var links = false

  init() {
    (storage, manager, container) = textStack(width: 0)
  }

  func update(_ b: NSCMarkdownBlock, theme: NSCMarkdownTheme, width: CGFloat) {
    if block === b && revision == b.revision && themeVersion == theme.version && self.width == width { return }
    let r = NSCMarkdownSpans.render(b, theme: theme)
    let from = b.patchFrom
    if block === b && revision == b.revision - 1 && themeVersion == theme.version && from >= 0 && from <= storage.length && from <= r.length {
      storage.beginEditing()
      storage.replaceCharacters(in: NSRange(location: from, length: storage.length - from), with: r.attributedSubstring(from: NSRange(location: from, length: r.length - from)))
      storage.endEditing()
    } else {
      storage.setAttributedString(r)
    }
    if links {
      let all = NSRange(location: 0, length: storage.length)
      storage.enumerateAttribute(tapKey, in: all) { v, range, _ in
        if let v { storage.addAttribute(.link, value: v, range: range) }
      }
    }
    if self.width != width {
      container.size = CGSize(width: width, height: .greatestFiniteMagnitude)
    }
    height = used(manager, container).height
    if manager.numberOfGlyphs > 0 {
      let line = manager.lineFragmentRect(forGlyphAt: 0, effectiveRange: nil)
      firstLine = (line.minY, line.height)
    } else {
      firstLine = (0, theme.font.lineHeight)
    }
    block = b
    revision = b.revision
    themeVersion = theme.version
    self.width = width
  }
}

final class Measurer {
  let storage = NSTextStorage()
  let manager = NSLayoutManager()
  let container = NSTextContainer(size: .zero)

  init() {
    container.lineFragmentPadding = 0
    manager.addTextContainer(container)
    storage.addLayoutManager(manager)
  }

  func size(_ s: NSAttributedString, width: CGFloat) -> CGSize {
    container.size = CGSize(width: width, height: .greatestFiniteMagnitude)
    storage.setAttributedString(s)
    return used(manager, container)
  }
}

/// Used size of laid-out text, without the empty line after a trailing newline.
func used(_ manager: NSLayoutManager, _ container: NSTextContainer) -> CGSize {
  manager.ensureLayout(for: container)
  var r = manager.usedRect(for: container)
  let extra = manager.extraLineFragmentRect
  if !extra.isEmpty && manager.numberOfGlyphs > 0 {
    r.size.height = max(0, extra.minY - r.minY)
  }
  return CGSize(width: ceil(r.width), height: ceil(r.height))
}

/// Scrolling stays on so the text view never resizes its container, which would discard the layout.
func noScroll(_ t: UITextView) {
  t.isScrollEnabled = true
  t.panGestureRecognizer.isEnabled = false
  #if !os(tvOS)
    t.scrollsToTop = false
  #endif
  t.showsVerticalScrollIndicator = false
  t.showsHorizontalScrollIndicator = false
  t.bounces = false
  t.contentInsetAdjustmentBehavior = .never
}

func textStack(width: CGFloat) -> (NSTextStorage, NSLayoutManager, NSTextContainer) {
  let c = NSTextContainer(size: CGSize(width: width, height: .greatestFiniteMagnitude))
  c.lineFragmentPadding = 0
  c.widthTracksTextView = false
  c.heightTracksTextView = false
  let m = NSLayoutManager()
  m.addTextContainer(c)
  let s = NSTextStorage()
  s.addLayoutManager(m)
  return (s, m, c)
}

final class CodeMetrics {
  let width: CGFloat

  init(width: CGFloat) {
    self.width = width
  }
}

// MARK: - Cells

class BlockCell: UICollectionViewCell {
  weak var owner: NSCMarkdownView?
  weak var block: NSCMarkdownBlock?
  var kind = ""
  var revision = -1
  var themeVersion = -1
  var gap: CGFloat = 0
  var lead: CGFloat = 0
  private var bars: [(view: UIView, x: CGFloat, fromGap: Bool)] = []
  private var markers: [(view: UIView, x: CGFloat, width: CGFloat)] = []
  private var barPool: [UIView] = []
  private var labelPool: [UILabel] = []
  private var imagePool: [UIImageView] = []
  var spokenMarker: String?
  /// Top and height of the first line, relative to the content, for list markers.
  var firstLine: (top: CGFloat, height: CGFloat) = (0, 22)

  override init(frame: CGRect) {
    super.init(frame: frame)
    contentView.clipsToBounds = false
  }

  required init?(coder: NSCoder) {
    fatalError()
  }

  var width: CGFloat = -1

  func bind(_ b: NSCMarkdownBlock, gap: CGFloat, lead: CGFloat, previous: [Int32], theme: NSCMarkdownTheme) {
    let w = owner?.itemWidth ?? 0
    if block === b && revision == b.revision && themeVersion == theme.version && self.gap == gap && width == w { return }
    self.gap = gap
    self.lead = lead
    bindContent(b, theme: theme)
    block = b
    width = w
    revision = b.revision
    themeVersion = theme.version
    decorate(b, previous: previous, theme: theme)
    setNeedsLayout()
  }

  func bindContent(_ b: NSCMarkdownBlock, theme: NSCMarkdownTheme) {}

  private func decorate(_ b: NSCMarkdownBlock, previous: [Int32], theme: NSCMarkdownTheme) {
    for bar in bars { bar.view.isHidden = true; barPool.append(bar.view) }
    for m in markers {
      m.view.isHidden = true
      if let l = m.view as? UILabel { labelPool.append(l) } else if let v = m.view as? UIImageView { imagePool.append(v) }
    }
    bars.removeAll()
    markers.removeAll()
    spokenMarker = nil
    let c = b.containers
    var x: CGFloat = 0
    var i = 0
    var lists = 0
    while i + 1 < c.count {
      let head = c[i]
      let kind = head & 0xFF
      let flags = (head >> 8) & 0xFF
      if kind == containerItem {
        if flags & containerFirst != 0 {
          addMarker(flags: flags, number: Int(c[i + 1]), depth: lists, x: x, theme: theme)
        }
        lists += 1
        x += theme.indent
      } else {
        let w = (theme.indent * 0.75).rounded()
        if kind == containerQuote {
          let continues = i + 1 < previous.count && previous[i] & 0xFF == containerQuote && previous[i] >> 16 == head >> 16
          let bar = barPool.popLast() ?? {
            let v = UIView()
            contentView.addSubview(v)
            return v
          }()
          bar.isHidden = false
          bar.backgroundColor = alertColor(Int(flags >> 4)) ?? theme.quoteBarColor
          bar.layer.cornerRadius = 1.5
          bars.append((bar, x + 2, !continues))
        }
        x += w
      }
      i += 2
    }
  }

  private func alertColor(_ kind: Int) -> UIColor? {
    switch kind {
    case 1: return .systemBlue
    case 2: return .systemGreen
    case 3: return .systemPurple
    case 4: return .systemOrange
    case 5: return .systemRed
    default: return nil
    }
  }

  private func addMarker(flags: Int32, number: Int, depth: Int, x: CGFloat, theme: NSCMarkdownTheme) {
    if flags & containerTask != 0 {
      let checked = flags & containerChecked != 0
      let v = imagePool.popLast() ?? {
        let v = UIImageView()
        v.contentMode = .center
        contentView.addSubview(v)
        return v
      }()
      v.isHidden = false
      let config = UIImage.SymbolConfiguration(pointSize: theme.font.pointSize * 0.9)
      v.image = UIImage(systemName: checked ? "checkmark.square.fill" : "square", withConfiguration: config)
      v.tintColor = checked ? theme.linkColor : theme.textColor.withAlphaComponent(0.6)
      markers.append((v, x, theme.indent - 4))
      spokenMarker = checked ? "checked" : "unchecked"
      return
    }
    let l = labelPool.popLast() ?? {
      let l = UILabel()
      l.textAlignment = .right
      contentView.addSubview(l)
      return l
    }()
    l.isHidden = false
    l.font = theme.font
    l.textColor = theme.textColor
    if flags & containerOrdered != 0 {
      l.text = "\(number)."
      spokenMarker = "\(number)."
    } else {
      l.text = ["•", "◦", "▪"][depth % 3]
      spokenMarker = "bullet"
    }
    markers.append((l, x, theme.indent - 6))
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let h = bounds.height
    for b in bars {
      let top = b.fromGap ? gap : 0
      b.view.frame = CGRect(x: b.x, y: top, width: 3, height: max(0, h - top))
    }
    for m in markers {
      m.view.frame = CGRect(x: m.x, y: gap + firstLine.top, width: m.width, height: firstLine.height)
    }
  }

  override func prepareForReuse() {
    super.prepareForReuse()
    block = nil
    revision = -1
  }
}

/// Draws laid-out text; cheaper than a text view, which is only made for selection.
final class TextCanvas: UIView {
  var layout: TextLayout?

  override init(frame: CGRect) {
    super.init(frame: frame)
    isOpaque = false
    backgroundColor = .clear
    contentMode = .topLeft
    isAccessibilityElement = true
  }

  required init?(coder: NSCoder) {
    fatalError()
  }

  override func draw(_ rect: CGRect) {
    guard let l = layout else { return }
    let range = l.manager.glyphRange(forBoundingRect: rect, in: l.container)
    l.manager.drawBackground(forGlyphRange: range, at: .zero)
    l.manager.drawGlyphs(forGlyphRange: range, at: .zero)
  }
}

final class TextCell: BlockCell, UITextViewDelegate {
  /// Backs the text view, which needs a container of its own.
  private let own: TextLayout = {
    let l = TextLayout()
    l.links = true
    return l
  }()
  let canvas = TextCanvas()
  private(set) var text: UITextView?
  private var textHeight: CGFloat = 0

  private var selecting: Bool { text.map { !$0.isHidden } ?? false }
  private var shown: TextLayout { selecting ? own : canvas.layout ?? own }
  var storage: NSTextStorage { shown.storage }
  var manager: NSLayoutManager { shown.manager }
  var container: NSTextContainer { shown.container }

  /// The view showing the text, in whose coordinates links are hit-tested.
  var surface: UIView { selecting ? text! : canvas }

  override init(frame: CGRect) {
    super.init(frame: frame)
    let tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
    canvas.addGestureRecognizer(tap)
    contentView.addSubview(canvas)
  }

  required init?(coder: NSCoder) {
    fatalError()
  }

  private func textView() -> UITextView {
    if let text { return text }
    let t = UITextView(frame: .zero, textContainer: own.container)
    #if !os(tvOS)
      t.isEditable = false
      t.dataDetectorTypes = []
    #endif
    noScroll(t)
    t.backgroundColor = .clear
    t.textContainerInset = .zero
    t.delegate = self
    contentView.addSubview(t)
    text = t
    return t
  }

  override func bindContent(_ b: NSCMarkdownBlock, theme: NSCMarkdownTheme) {
    guard let owner else { return }
    let width = owner.itemWidth
    let w = max(1, width - lead)
    let l: TextLayout
    if owner.selectable {
      let t = textView()
      t.isHidden = false
      t.linkTextAttributes = [:]
      own.update(b, theme: theme, width: w)
      l = own
      canvas.isHidden = true
      canvas.layout = nil
    } else {
      text?.isHidden = true
      l = owner.textLayout(b, width: w)
      canvas.isHidden = false
      canvas.layout = l
      canvas.setNeedsDisplay()
    }
    textHeight = l.height
    owner.store(b, l.height, width: width)
    firstLine = l.firstLine
  }

  override func bind(_ b: NSCMarkdownBlock, gap: CGFloat, lead: CGFloat, previous: [Int32], theme: NSCMarkdownTheme) {
    super.bind(b, gap: gap, lead: lead, previous: previous, theme: theme)
    var traits: UIAccessibilityTraits = .staticText
    if b.kind == kindHeading { traits.insert(.header) }
    let spoken = spokenText(storage)
    let label = spokenMarker.map { "\($0), \(spoken)" } ?? (spoken == storage.string ? nil : spoken)
    if let text, !text.isHidden {
      text.accessibilityTraits = traits
      text.accessibilityLabel = label
    } else {
      canvas.accessibilityTraits = traits
      canvas.accessibilityLabel = label ?? spoken
      canvas.accessibilityCustomActions = linkActions()
    }
  }

  private func linkActions() -> [UIAccessibilityCustomAction]? {
    var actions: [UIAccessibilityCustomAction] = []
    storage.enumerateAttribute(tapKey, in: NSRange(location: 0, length: storage.length)) { v, r, _ in
      guard let v else { return }
      let url = (v as? URL)?.absoluteString ?? "\(v)"
      let name = url.hasPrefix(spoilerScheme) ? "Reveal spoiler" : "Open \(storage.attributedSubstring(from: r).string)"
      actions.append(UIAccessibilityCustomAction(name: name) { [weak self] _ in
        self?.owner?.open(url)
        return true
      })
    }
    return actions.isEmpty ? nil : actions
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let f = CGRect(x: lead, y: gap, width: max(1, bounds.width - lead), height: max(textHeight, bounds.height - gap))
    if canvas.frame != f {
      canvas.frame = f
      canvas.setNeedsDisplay()
    }
    text?.frame = f
  }

  @objc private func tapped(_ g: UITapGestureRecognizer) {
    let p = g.location(in: canvas)
    if let url = linkAt(manager, container, storage, p) {
      owner?.open(url)
    }
  }

  #if !os(tvOS)
  @available(iOS 17.0, *)
  func textView(_ textView: UITextView, primaryActionFor textItem: UITextItem, defaultAction: UIAction) -> UIAction? {
    if case let .link(url) = textItem.content {
      return UIAction { [weak self] _ in self?.owner?.open(url.absoluteString) }
    }
    return defaultAction
  }

  func textView(_ textView: UITextView, shouldInteractWith URL: URL, in characterRange: NSRange, interaction: UITextItemInteraction) -> Bool {
    if interaction == .invokeDefaultAction {
      owner?.open(URL.absoluteString)
      return false
    }
    return true
  }
  #endif
}

/// The text with hidden spoilers read as "spoiler" and math as its TeX.
func spokenText(_ s: NSAttributedString) -> String {
  var out = ""
  var changed = false
  s.enumerateAttributes(in: NSRange(location: 0, length: s.length)) { attrs, r, _ in
    if let v = attrs[tapKey] as? String, v.hasPrefix(spoilerScheme) {
      changed = true
      if !out.hasSuffix("spoiler") { out += "spoiler" }
    } else if let m = attrs[.attachment] as? MathAttachment {
      changed = true
      out += m.tex
    } else {
      out += s.attributedSubstring(from: r).string
    }
  }
  return changed ? out : s.string
}

func linkAt(_ manager: NSLayoutManager, _ container: NSTextContainer, _ storage: NSTextStorage, _ p: CGPoint) -> String? {
  if storage.length == 0 { return nil }
  let g = manager.glyphIndex(for: p, in: container)
  let rect = manager.boundingRect(forGlyphRange: NSRange(location: g, length: 1), in: container)
  guard rect.insetBy(dx: -4, dy: -4).contains(p) else { return nil }
  let ci = manager.characterIndexForGlyph(at: g)
  guard ci < storage.length else { return nil }
  let v = storage.attribute(tapKey, at: ci, effectiveRange: nil)
  if let s = v as? String { return s }
  if let s = v as? NSString { return s as String }
  if let u = v as? URL { return u.absoluteString }
  return nil
}

final class CodeCell: BlockCell, UITextViewDelegate {
  let background = UIView()
  let langLabel = UILabel()
  let copyButton = UIButton(type: .system)
  let scroll = UIScrollView()
  let storage: NSTextStorage
  let manager: NSLayoutManager
  let container: NSTextContainer
  let text: UITextView
  private var tap: UITapGestureRecognizer!
  private var insets = UIEdgeInsets.zero
  private var textSize = CGSize.zero

  override init(frame: CGRect) {
    (storage, manager, container) = textStack(width: .greatestFiniteMagnitude)
    text = UITextView(frame: .zero, textContainer: container)
    super.init(frame: frame)
    background.layer.cornerRadius = 8
    contentView.addSubview(background)
    langLabel.font = .monospacedSystemFont(ofSize: 12, weight: .medium)
    langLabel.textColor = .secondaryLabel
    contentView.addSubview(langLabel)
    copyButton.setPreferredSymbolConfiguration(UIImage.SymbolConfiguration(pointSize: 13), forImageIn: .normal)
    copyButton.setImage(UIImage(systemName: "doc.on.doc"), for: .normal)
    copyButton.accessibilityLabel = "Copy code"
    copyButton.addTarget(self, action: #selector(copyCode), for: .touchUpInside)
    contentView.addSubview(copyButton)
    scroll.showsHorizontalScrollIndicator = false
    scroll.alwaysBounceHorizontal = false
    scroll.contentInsetAdjustmentBehavior = .never
    contentView.addSubview(scroll)
    #if !os(tvOS)
      text.isEditable = false
      text.dataDetectorTypes = []
    #endif
    noScroll(text)
    text.backgroundColor = .clear
    text.textContainerInset = .zero
    text.delegate = self
    container.widthTracksTextView = false
    container.heightTracksTextView = false
    tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
    tap.cancelsTouchesInView = false
    text.addGestureRecognizer(tap)
    scroll.addSubview(text)
  }

  required init?(coder: NSCoder) {
    fatalError()
  }

  override func bindContent(_ b: NSCMarkdownBlock, theme: NSCMarkdownTheme) {
    guard let owner else { return }
    let selectable = owner.selectable
    text.isSelectable = selectable
    tap.isEnabled = !selectable
    background.backgroundColor = theme.codeBackground
    copyButton.tintColor = .secondaryLabel
    var corners: CACornerMask = []
    if b.flags & flagFirstChunk != 0 { corners.formUnion([.layerMinXMinYCorner, .layerMaxXMinYCorner]) }
    if b.flags & flagLastChunk != 0 { corners.formUnion([.layerMinXMaxYCorner, .layerMaxXMaxYCorner]) }
    background.layer.maskedCorners = corners
    let first = b.flags & flagFirstChunk != 0
    langLabel.isHidden = !first
    copyButton.isHidden = !first
    let lang = b.content?.lang as String? ?? ""
    langLabel.text = lang
    insets = owner.codeInsets(b)
    container.size = CGSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
    let r = NSCMarkdownSpans.render(b, theme: theme)
    let from = b.patchFrom
    if block === b && revision == b.revision - 1 && themeVersion == theme.version && from >= 0 && from <= storage.length && from <= r.length {
      storage.beginEditing()
      storage.replaceCharacters(in: NSRange(location: from, length: storage.length - from), with: r.attributedSubstring(from: NSRange(location: from, length: r.length - from)))
      storage.endEditing()
    } else {
      storage.setAttributedString(r)
    }
    textSize = used(manager, container)
    b.layout = CodeMetrics(width: textSize.width)
    owner.store(b, ceil(textSize.height + insets.top + insets.bottom), width: owner.itemWidth)
    firstLine = (0, first ? codeHeader : theme.font.lineHeight)
    text.accessibilityLabel = first ? (lang.isEmpty ? "Code block" : "Code block, \(lang)") : nil
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let w = max(1, bounds.width - lead)
    let h = max(0, bounds.height - gap)
    background.frame = CGRect(x: lead, y: gap, width: w, height: h)
    langLabel.frame = CGRect(x: lead + codePad, y: gap, width: w - 2 * codePad - 32, height: codeHeader)
    copyButton.frame = CGRect(x: lead + w - 40, y: gap, width: 40, height: codeHeader)
    let sh = max(0, h - insets.top - insets.bottom)
    scroll.frame = CGRect(x: lead, y: gap + insets.top, width: w, height: sh)
    let tw = max(textSize.width, w - insets.left - insets.right)
    text.frame = CGRect(x: insets.left, y: 0, width: tw, height: max(textSize.height, sh))
    scroll.contentSize = CGSize(width: tw + insets.left + insets.right, height: sh)
  }

  @objc private func copyCode() {
    guard let owner, let b = block else { return }
    #if !os(tvOS)
      UIPasteboard.general.string = owner.codeText(b)
    #endif
    copyButton.setImage(UIImage(systemName: "checkmark"), for: .normal)
    DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
      self?.copyButton.setImage(UIImage(systemName: "doc.on.doc"), for: .normal)
    }
  }

  @objc private func tapped(_ g: UITapGestureRecognizer) {
    if let url = linkAt(manager, container, storage, g.location(in: text)) {
      owner?.open(url)
    }
  }
}

final class RuleCell: BlockCell {
  let line = UIView()

  override init(frame: CGRect) {
    super.init(frame: frame)
    contentView.addSubview(line)
    isAccessibilityElement = false
  }

  required init?(coder: NSCoder) {
    fatalError()
  }

  override func bindContent(_ b: NSCMarkdownBlock, theme: NSCMarkdownTheme) {
    line.backgroundColor = theme.ruleColor
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    line.frame = CGRect(x: lead, y: gap + (ruleHeight - 1) / 2, width: max(0, bounds.width - lead), height: 1)
  }
}

final class TableLayout {
  let columns: [CGFloat]
  let rows: [CGFloat]
  let cells: [(row: Int, col: Int, text: NSAttributedString)]
  let headRows: Int
  let size: CGSize

  init(_ b: NSCMarkdownBlock, theme: NSCMarkdownTheme, width: CGFloat) {
    let pad = CGSize(width: 10, height: 6)
    guard let c = b.content, let t = c.table else {
      columns = [0]
      rows = [0]
      cells = []
      headRows = 0
      size = .zero
      return
    }
    let r = NSCMarkdownSpans.render(b, theme: theme)
    let ncols = t.aligns.count
    let maxCol = max(80, min(280, width * 0.85))
    var nrows = 0
    var list = [(row: Int, col: Int, text: NSAttributedString)]()
    let bold = theme.font(level: 0, traits: NSCMarkdownTheme.bold)
    var i = 0
    while i + 3 < t.cells.count {
      let row = Int(t.cells[i]), col = Int(t.cells[i + 1])
      let s = Int(t.cells[i + 2]), e = Int(t.cells[i + 3])
      i += 4
      guard s <= e, e <= r.length, col < ncols else { continue }
      let m = NSMutableAttributedString(attributedString: r.attributedSubstring(from: NSRange(location: s, length: e - s)))
      let p = NSMutableParagraphStyle()
      switch t.aligns[col] {
      case 2: p.alignment = .center
      case 3: p.alignment = .right
      default: p.alignment = .natural
      }
      let all = NSRange(location: 0, length: m.length)
      m.addAttribute(.paragraphStyle, value: p, range: all)
      if row < Int(t.headRows) { m.addAttribute(.font, value: bold, range: all) }
      m.enumerateAttribute(tapKey, in: all) { v, range, _ in
        if v != nil { m.addAttribute(.foregroundColor, value: theme.linkColor, range: range) }
      }
      list.append((row, col, m))
      nrows = max(nrows, row + 1)
    }
    var colW = [CGFloat](repeating: 40, count: ncols)
    let opts: NSStringDrawingOptions = [.usesLineFragmentOrigin, .usesFontLeading]
    for cell in list {
      let w = ceil(cell.text.boundingRect(with: CGSize(width: maxCol, height: .greatestFiniteMagnitude), options: opts, context: nil).width)
      colW[cell.col] = max(colW[cell.col], min(maxCol, w))
    }
    var rowH = [CGFloat](repeating: ceil(theme.font.lineHeight), count: nrows)
    for cell in list {
      let h = ceil(cell.text.boundingRect(with: CGSize(width: colW[cell.col], height: .greatestFiniteMagnitude), options: opts, context: nil).height)
      rowH[cell.row] = max(rowH[cell.row], h)
    }
    var xs: [CGFloat] = [0]
    for w in colW { xs.append(xs.last! + w + 2 * pad.width) }
    var ys: [CGFloat] = [0]
    for h in rowH { ys.append(ys.last! + h + 2 * pad.height) }
    columns = xs
    rows = ys
    cells = list
    headRows = Int(t.headRows)
    size = CGSize(width: xs.last! + 1, height: ys.last! + 1)
  }

  func rect(_ row: Int, _ col: Int) -> CGRect {
    CGRect(x: columns[col], y: rows[row], width: columns[col + 1] - columns[col], height: rows[row + 1] - rows[row])
  }
}

final class TableGrid: UIView {
  var table: TableLayout?
  var border: UIColor = .separator
  var header: UIColor = .clear
  var first = true
  var last = true

  override init(frame: CGRect) {
    super.init(frame: frame)
    backgroundColor = .clear
    contentMode = .redraw
    isAccessibilityElement = false
  }

  required init?(coder: NSCoder) {
    fatalError()
  }

  override func draw(_ rect: CGRect) {
    guard let t = table, let ctx = UIGraphicsGetCurrentContext() else { return }
    if t.headRows > 0 && t.rows.count > t.headRows {
      header.setFill()
      ctx.fill(CGRect(x: 0, y: 0, width: t.columns.last!, height: t.rows[t.headRows]))
    }
    for cell in t.cells {
      let r = t.rect(cell.row, cell.col).insetBy(dx: 10, dy: 6)
      cell.text.draw(with: r, options: [.usesLineFragmentOrigin, .usesFontLeading], context: nil)
    }
    border.setStroke()
    ctx.setLineWidth(1)
    let w = t.columns.last!
    let h = t.rows.last!
    for (i, y) in t.rows.enumerated() where (i > 0 || first) && (i < t.rows.count - 1 || last) {
      ctx.move(to: CGPoint(x: 0, y: y + 0.5))
      ctx.addLine(to: CGPoint(x: w, y: y + 0.5))
    }
    for x in t.columns {
      ctx.move(to: CGPoint(x: x + 0.5, y: 0))
      ctx.addLine(to: CGPoint(x: x + 0.5, y: h))
    }
    ctx.strokePath()
  }
}

final class TableCell: BlockCell {
  let scroll = UIScrollView()
  let grid = TableGrid()
  private var elements: [UIAccessibilityElement] = []

  override init(frame: CGRect) {
    super.init(frame: frame)
    scroll.showsHorizontalScrollIndicator = false
    scroll.contentInsetAdjustmentBehavior = .never
    scroll.addSubview(grid)
    contentView.addSubview(scroll)
    let tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
    grid.addGestureRecognizer(tap)
  }

  required init?(coder: NSCoder) {
    fatalError()
  }

  override func bindContent(_ b: NSCMarkdownBlock, theme: NSCMarkdownTheme) {
    guard let owner else { return }
    let w = max(1, owner.itemWidth - lead)
    let t: TableLayout
    if let cached = b.layout as? TableLayout, b.measuredRevision == b.revision, b.measuredTheme == theme.version, b.measuredWidth == owner.itemWidth {
      t = cached
    } else {
      t = TableLayout(b, theme: theme, width: w)
      b.layout = t
      owner.store(b, ceil(t.size.height), width: owner.itemWidth)
    }
    grid.table = t
    grid.border = theme.tableBorderColor
    grid.header = theme.codeBackground
    grid.first = b.flags & flagFirstChunk != 0
    grid.last = b.flags & flagLastChunk != 0
    grid.frame = CGRect(origin: .zero, size: t.size)
    grid.setNeedsDisplay()
    scroll.contentSize = t.size
    firstLine = (0, t.rows.count > 1 ? t.rows[1] : theme.font.lineHeight)
    elements = t.cells.map { cell in
      let e = UIAccessibilityElement(accessibilityContainer: grid)
      e.accessibilityLabel = cell.text.string
      e.accessibilityFrameInContainerSpace = t.rect(cell.row, cell.col)
      e.accessibilityTraits = cell.row < t.headRows ? [.header] : [.staticText]
      return e
    }
    grid.accessibilityElements = elements
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    scroll.frame = CGRect(x: lead, y: gap, width: max(1, bounds.width - lead), height: max(0, bounds.height - gap))
  }

  func link(at p: CGPoint) -> String? {
    guard let t = grid.table else { return nil }
    for cell in t.cells where t.rect(cell.row, cell.col).contains(p) {
      var found: String?
      cell.text.enumerateAttribute(tapKey, in: NSRange(location: 0, length: cell.text.length)) { v, _, stop in
        if let s = v as? String { found = s } else if let s = v as? NSString { found = s as String } else if let u = v as? URL { found = u.absoluteString }
        if found != nil { stop.pointee = true }
      }
      return found
    }
    return nil
  }

  @objc private func tapped(_ g: UITapGestureRecognizer) {
    if let url = link(at: g.location(in: grid)) { owner?.open(url) }
  }
}
