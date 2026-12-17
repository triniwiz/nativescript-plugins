//
//  NSCPdfPreviewRenderer.swift
//  PdfNative
//

import UIKit

/// Renders low-resolution whole-page previews shown while full-resolution tiles are pending.
final class NSCPdfPreviewRenderer {
  static let costLimit: Int = {
    let memory = ProcessInfo.processInfo.physicalMemory
    return Int(min(UInt64(64 << 20), max(UInt64(16 << 20), memory / 64)))
  }()

  let cache = NSCache<NSNumber, CGImage>()
  var onReady: ((Int, CGImage) -> Void)?

  private let queue = DispatchQueue(label: "io.github.triniwiz.plugins.pdf.preview", qos: .userInitiated)
  private let lock = NSLock()
  private var pending = Set<Int>()
  private var wanted: Range<Int> = 0..<0
  private var generation = 0
  private var fastScrolling = false
  private weak var document: NSCPdfDocument?

  init() {
    cache.totalCostLimit = NSCPdfPreviewRenderer.costLimit
  }

  var isFastScrolling: Bool {
    get {
      lock.lock(); defer { lock.unlock() }
      return fastScrolling
    }
    set {
      lock.lock(); fastScrolling = newValue; lock.unlock()
    }
  }

  func reset(document: NSCPdfDocument?) {
    lock.lock()
    generation &+= 1
    pending.removeAll()
    wanted = 0..<0
    self.document = document
    lock.unlock()
    cache.removeAllObjects()
  }

  func setWanted(_ range: Range<Int>) {
    lock.lock(); wanted = range; lock.unlock()
  }

  func preview(for page: Int) -> CGImage? {
    return cache.object(forKey: NSNumber(value: page))
  }

  /// `size` is the on-screen page size in points, `pdfWidth` the page width in PDF units.
  func request(page: Int, size: CGSize, pdfWidth: CGFloat) {
    guard size.width > 0, size.height > 0, pdfWidth > 0 else { return }
    lock.lock()
    if pending.contains(page) {
      lock.unlock()
      return
    }
    pending.insert(page)
    let gen = generation
    lock.unlock()

    queue.async { [weak self] in
      guard let self = self else { return }
      self.lock.lock()
      let document = self.document
      let current = gen == self.generation
      if !current || !self.wanted.contains(page) || document == nil {
        if current { self.pending.remove(page) }
        self.lock.unlock()
        return
      }
      self.lock.unlock()

      let image = document?.renderTileWithViewportOffset(
        Int32(page),
        viewportWidth: size.width,
        viewportHeight: size.height,
        scale: size.width / pdfWidth,
        x: 0, y: 0,
        width: size.width,
        height: size.height
      )

      self.lock.lock()
      let valid = gen == self.generation
      if valid { self.pending.remove(page) }
      self.lock.unlock()
      guard valid, let image = image else { return }

      self.cache.setObject(image, forKey: NSNumber(value: page), cost: image.bytesPerRow * image.height)
      DispatchQueue.main.async { [weak self] in
        guard let self = self else { return }
        self.lock.lock()
        let stillValid = gen == self.generation
        self.lock.unlock()
        if stillValid {
          self.onReady?(page, image)
        }
      }
    }
  }
}
