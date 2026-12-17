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
