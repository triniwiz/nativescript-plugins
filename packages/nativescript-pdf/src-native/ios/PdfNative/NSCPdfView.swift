//
//  NSCPdfView.swift
//  PdfNative
//
//  Created by Osei Fortune on 25/06/2025.
//

import UIKit

@objc(NSCPdfView)
@objcMembers
public class NSCPdfView: UIView {

  private var scrollView: NSCPdfScrollView!
  private let toastView = UIView()
  private let toastLabel = UILabel()
  private var toastTimer: Timer?

  public var onLoaded: ((NSCPdfDocument) -> Void)?
  public var onError: ((Error?) -> Void)?
  public var onPageChange: ((Int) -> Void)?
  public var onZoomChange: ((CGFloat) -> Void)?
  /// Bytes received and expected; expected is -1 when the server sends no length.
  public var onLoadProgress: ((Int64, Int64) -> Void)?
  /// Link JSON: `{page, rect, url}` or `{page, rect, destination}`.
  public var onLinkTap: ((String) -> Void)? {
    get { scrollView.onLinkTap }
    set { scrollView.onLinkTap = newValue }
  }
  /// Pages searched, page count and matches so far.
  public var onSearchProgress: ((Int, Int, Int) -> Void)? {
    get { scrollView.onSearchProgress }
    set { scrollView.onSearchProgress = newValue }
  }
  /// Match count and whether the search was cancelled.
  public var onSearchFinished: ((Int, Bool) -> Void)? {
    get { scrollView.onSearchFinished }
    set { scrollView.onSearchFinished = newValue }
  }
  public var onSearchMatchChanged: ((Int) -> Void)? {
    get { scrollView.onSearchMatchChanged }
    set { scrollView.onSearchMatchChanged = newValue }
  }
  /// 0-based page (-1 when cleared), text and Float32 view-space rects.
  public var onSelectionChanged: ((Int, String, NSData) -> Void)? {
    get { scrollView.onSelectionChanged }
    set { scrollView.onSelectionChanged = newValue }
  }

  public var linksEnabled: Bool {
    get { scrollView.linksEnabled }
    set { scrollView.linksEnabled = newValue }
  }

  public var textSelectionEnabled: Bool {
    get { scrollView.textSelectionEnabled }
    set { scrollView.textSelectionEnabled = newValue }
  }

  public var zoomEnabled: Bool {
    get { scrollView.zoomEnabled }
    set { scrollView.zoomEnabled = newValue }
  }

  public var doubleTapZoomEnabled: Bool {
    get { scrollView.doubleTapZoomEnabled }
    set { scrollView.doubleTapZoomEnabled = newValue }
  }

  /// User scrolling and flinging; programmatic navigation still scrolls.
  public var scrollEnabled: Bool {
    get { scrollView.isScrollEnabled }
    set { scrollView.isScrollEnabled = newValue }
  }

  public var copyEnabled: Bool {
    get { scrollView.copyEnabled }
    set { scrollView.copyEnabled = newValue }
  }

  public var searchHighlightsEnabled: Bool {
    get { scrollView.searchHighlightsEnabled }
    set { scrollView.searchHighlightsEnabled = newValue }
  }

  public var annotationsEnabled: Bool {
    return scrollView.annotationsEnabled
  }

  public var formsEnabled: Bool {
    return scrollView.formsEnabled
  }

  public func setRenderFlags(_ annotations: Bool, _ forms: Bool) {
    scrollView.setRenderFlags(annotations, forms)
  }

  public var searchHighlightColor: UIColor {
    get { scrollView.searchHighlightColor }
    set { scrollView.searchHighlightColor = newValue }
  }

  public var searchCurrentColor: UIColor {
    get { scrollView.searchCurrentColor }
    set { scrollView.searchCurrentColor = newValue }
  }

  public var selectionColor: UIColor {
    get { scrollView.selectionColor }
    set { scrollView.selectionColor = newValue }
  }

  public var selectedText: String {
    return scrollView.selectedText
  }

  /// 0-based, -1 without a selection.
  public var selectedPage: Int {
    return scrollView.selectedPage
  }

  public func selectionRectsData() -> NSData {
    return scrollView.selectionRectsData()
  }

  public func clearSelection() {
    scrollView.clearSelection()
  }

  /// Starts at 0-based `startPage`, wrapping around.
  public func search(_ query: String, _ matchCase: Bool, _ wholeWord: Bool, _ startPage: Int) {
    scrollView.search(query, matchCase, wholeWord, startPage)
  }

  public func cancelSearch() {
    scrollView.cancelSearch()
  }

  public func clearSearch() {
    scrollView.clearSearch()
  }

  public var isSearching: Bool {
    return scrollView.isSearching
  }

  public var searchMatchCount: Int {
    return scrollView.searchMatchCount
  }

  public var searchMatchIndex: Int {
    return scrollView.searchMatchIndex
  }

  /// Float32 `[page index, start, length, rect count, (x, y, width, height)...]` per match.
  public func searchMatchesData() -> NSData {
    return scrollView.searchMatchesData()
  }

  public func searchMatchData(_ index: Int) -> NSData? {
    return scrollView.searchMatchData(index)
  }

  public func nextMatch(_ animated: Bool) {
    scrollView.nextMatch(animated)
  }

  public func previousMatch(_ animated: Bool) {
    scrollView.previousMatch(animated)
  }

  /// 0-based page; view-space point, NaN when absent.
  public func goTo(_ page: Int, _ x: CGFloat, _ y: CGFloat, _ animated: Bool) {
    scrollView.goTo(page, x, y, animated)
  }

  /// Setting a document cancels any pending load.
  public var document: NSCPdfDocument? {
    get { return scrollView.document }
    set {
      scrollView.cancelLoad()
      scrollView.document = newValue
    }
  }

  /// 1-based page that fills most of the viewport.
  public var currentPage: Int {
    get { return scrollView.currentPage }
    set { scrollView.currentPage = newValue }
  }

  public var pageCount: Int {
    return scrollView.pageCount
  }

  public var fitMode: NSCPdfFitMode {
    get { scrollView.fitMode }
    set { scrollView.fitMode = newValue }
  }

  public var scrollDirection: NSCPdfScrollDirection {
    get { scrollView.scrollDirection }
    set { scrollView.scrollDirection = newValue }
  }

  public var pagingEnabled: Bool {
    get { scrollView.pageSnapping }
    set { scrollView.pageSnapping = newValue }
  }

  public var pageSpacing: CGFloat {
    get { scrollView.pageSpacing }
    set { scrollView.pageSpacing = newValue }
  }

  public var pageBackgroundColor: UIColor {
    get { scrollView.pageBackgroundColor }
    set { scrollView.pageBackgroundColor = newValue }
  }

  public var showsPageIndicator = true {
    didSet {
      if !showsPageIndicator { toastView.alpha = 0 }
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
    toastTimer?.invalidate()
    scrollView.cancelLoad()
  }

  private func setup() {
    if #available(iOS 13.0, *) {
      backgroundColor = UIColor.systemBackground
    }
    clipsToBounds = true

    scrollView = NSCPdfScrollView(frame: bounds)
    scrollView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    addSubview(scrollView)

    toastView.backgroundColor = UIColor.black.withAlphaComponent(0.7)
    toastView.layer.cornerRadius = 12
    toastView.clipsToBounds = true
    toastView.alpha = 0
    toastView.isUserInteractionEnabled = false
    toastLabel.textColor = .white
    toastLabel.font = UIFont.systemFont(ofSize: 14, weight: .semibold)
    toastLabel.textAlignment = .center
    toastView.addSubview(toastLabel)
    addSubview(toastView)

    scrollView.onLoaded = { [weak self] document in
      self?.onLoaded?(document)
    }
    scrollView.onError = { [weak self] error in
      self?.onError?(error)
    }
    scrollView.onPageChange = { [weak self] page in
      guard let self = self else { return }
      self.updateToast(page)
      self.onPageChange?(page)
    }
    scrollView.onZoomChange = { [weak self] scale in
      self?.onZoomChange?(scale)
    }
    scrollView.onLoadProgress = { [weak self] loaded, total in
      self?.onLoadProgress?(loaded, total)
    }
    scrollView.onScrollStateChange = { [weak self] scrolling in
      guard let self = self else { return }
      if scrolling {
        self.showToast()
      } else {
        self.scheduleToastHide()
      }
    }
  }

  public override func layoutSubviews() {
    super.layoutSubviews()
    scrollView.frame = bounds
    layoutToast()
  }

  private func layoutToast() {
    let hPadding: CGFloat = 12
    let vPadding: CGFloat = 8
    let size = toastLabel.sizeThatFits(CGSize(width: bounds.width * 0.6, height: .greatestFiniteMagnitude))
    let w = size.width + hPadding * 2
    let h = size.height + vPadding * 2
    toastView.frame = CGRect(x: safeAreaInsets.left + 12, y: safeAreaInsets.top + 12, width: w, height: h)
    toastLabel.frame = CGRect(x: hPadding, y: vPadding, width: size.width, height: size.height)
  }

  private func updateToast(_ page: Int) {
    let total = scrollView.pageCount
    guard showsPageIndicator, total > 0, page > 0 else { return }
    toastLabel.text = "\(page) of \(total)"
    layoutToast()
    showToast()
    scheduleToastHide()
  }

  private func showToast() {
    guard showsPageIndicator, scrollView.pageCount > 0, toastLabel.text != nil else { return }
    toastTimer?.invalidate()
    toastTimer = nil
    if toastView.alpha < 1 {
      UIView.animate(withDuration: 0.15) {
        self.toastView.alpha = 1
      }
    }
  }

  private func scheduleToastHide() {
    toastTimer?.invalidate()
    toastTimer = Timer.scheduledTimer(withTimeInterval: 1.5, repeats: false) { [weak self] _ in
      guard let self = self else { return }
      self.toastTimer = nil
      UIView.animate(withDuration: 0.3) {
        self.toastView.alpha = 0
      }
    }
  }

  public func loadFromBytes(_ bytes: NSData, _ password: String?) {
    scrollView.loadFromBytes(bytes, password)
  }

  public func loadFromPath(_ path: String, _ password: String?) {
    scrollView.loadFromPath(path, password)
  }

  public func loadFromUrl(_ url: String, _ password: String?) {
    scrollView.loadFromUrl(url, password)
  }

  public func cancelLoad() {
    scrollView.cancelLoad()
  }

  /// Scrolls to a 1-based page.
  public func goToPage(_ page: Int, animated: Bool) {
    scrollView.goToPage(page, animated: animated)
  }

  public func scrollToPage(_ page: Int, animated: Bool = true) {
    scrollView.goToPage(page, animated: animated)
  }

  public func zoomTo(_ scale: CGFloat, animated: Bool) {
    scrollView.zoomTo(scale, animated: animated)
  }

  public var zoomScale: CGFloat {
    get { return scrollView.zoomScale }
    set { scrollView.zoomTo(newValue, animated: false) }
  }

  public var minimumZoomScale: CGFloat {
    get { return scrollView.minimumZoomScale }
    set {
      scrollView.minimumZoomScale = newValue
      if scrollView.zoomScale < newValue {
        scrollView.zoomTo(newValue, animated: false)
      }
    }
  }

  public var maximumZoomScale: CGFloat {
    get { return scrollView.maximumZoomScale }
    set {
      scrollView.maximumZoomScale = newValue
      if scrollView.zoomScale > newValue {
        scrollView.zoomTo(newValue, animated: false)
      }
    }
  }

  public func trimMemory() {
    scrollView.trimMemory()
  }
}
