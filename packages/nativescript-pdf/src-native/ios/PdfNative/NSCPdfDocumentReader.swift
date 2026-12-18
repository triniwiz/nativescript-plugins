import Foundation
import UIKit

@objcMembers
@objc(NSCPdfSaveOptions)
public class NSCPdfSaveOptions: NSObject {
  public var incremental = false
  public var removeSecurity = false
  public var encrypt = false
  public var userPassword: String?
  public var ownerPassword: String?
  /// `/P` permission bits.
  public var permissions: UInt32 = 0xFFFF_FFFC
  /// 0 AES-256, 1 AES-128, 2 RC4.
  public var algorithm: UInt32 = 0

  func withNative<T>(_ body: (UnsafePointer<PdfNativeCSaveOptions>) -> T) -> T {
    return NSCPdfSaveOptions.withCString(userPassword) { user in
      NSCPdfSaveOptions.withCString(ownerPassword) { owner in
        var options = PdfNativeCSaveOptions(
          incremental: incremental,
          remove_security: removeSecurity,
          encrypt: encrypt,
          user_password: user,
          owner_password: owner,
          permissions: permissions,
          algorithm: algorithm
        )
        return body(&options)
      }
    }
  }

  static func withCString<T>(_ value: String?, _ body: (UnsafePointer<CChar>?) -> T) -> T {
    guard let value = value else { return body(nil) }
    return value.withCString { body($0) }
  }
}

@objcMembers
@objc(NSCPdfSearchTask)
public class NSCPdfSearchTask: NSObject {
  fileprivate var search: OpaquePointer?
  private let lock = NSLock()
  private var cancelled = false

  public var isCancelled: Bool {
    lock.lock(); defer { lock.unlock() }
    return cancelled
  }

  public func cancel() {
    lock.lock()
    cancelled = true
    if let search = search {
      pdf_native_search_cancel(search)
    }
    lock.unlock()
  }

  fileprivate func attach(_ search: OpaquePointer?) {
    lock.lock()
    self.search = search
    if cancelled, let search = search {
      pdf_native_search_cancel(search)
    }
    lock.unlock()
  }

  fileprivate func detach() {
    lock.lock()
    let search = self.search
    self.search = nil
    lock.unlock()
    if let search = search {
      pdf_native_search_release(search)
    }
  }
}

/// Collects packed search records (`[page, pagesSearched, matchCount, matches...]`) off the main
/// thread and hands them to the main queue in batches.
final class NSCPdfSearchCollector {
  private let lock = NSLock()
  private var pending: [Float] = []
  private var scheduled = false
  private let onBatch: (Data) -> Void
  let task: NSCPdfSearchTask

  init(task: NSCPdfSearchTask, onBatch: @escaping (Data) -> Void) {
    self.task = task
    self.onBatch = onBatch
  }

  func append(page: UInt32, packed: UnsafePointer<Float>?, length: Int, matches: UInt32, searched: UInt32) {
    lock.lock()
    pending.append(Float(page))
    pending.append(Float(searched))
    pending.append(Float(matches))
    if let packed = packed, length > 0 {
      pending.append(contentsOf: UnsafeBufferPointer(start: packed, count: length))
    }
    let schedule = !scheduled
    scheduled = true
    lock.unlock()
    if schedule {
      DispatchQueue.main.async { self.flush() }
    }
  }

  func flush() {
    lock.lock()
    scheduled = false
    let records = pending
    pending.removeAll(keepingCapacity: true)
    lock.unlock()
    guard !records.isEmpty, !task.isCancelled else { return }
    onBatch(records.withUnsafeBufferPointer { Data(buffer: $0) })
  }
}

private let searchCallback: PdfNativeSearchCallback = { context, page, packed, length, matches, searched, _ in
  guard let context = context else { return false }
  let collector = Unmanaged<NSCPdfSearchCollector>.fromOpaque(context).takeUnretainedValue()
  if collector.task.isCancelled { return false }
  collector.append(page: page, packed: packed, length: Int(length), matches: matches, searched: searched)
  return true
}

extension NSCPdfDocument {
  static let workQueue = DispatchQueue(label: "io.github.triniwiz.plugins.pdf.document", qos: .userInitiated, attributes: .concurrent)

  static func error(_ code: Int, _ message: String) -> NSError {
    return NSError(domain: "NSCPdfDocument", code: code, userInfo: [NSLocalizedDescriptionKey: message])
  }

  static func takeString(_ value: UnsafeMutablePointer<CChar>?) -> String? {
    guard let value = value else { return nil }
    let string = String(cString: value)
    pdf_native_string_release(value)
    return string
  }

  /// Runs `body` with the native document unless it is closed; background work must use this.
  func withDocument<T>(_ fallback: T, _ body: (OpaquePointer) -> T) -> T {
    lifecycleLock.lock()
    guard let document = pdfDocument, !closeRequested else {
      lifecycleLock.unlock()
      return fallback
    }
    activeTasks += 1
    lifecycleLock.unlock()
    let result = body(document)
    endTask()
    return result
  }

  private func endTask() {
    lifecycleLock.lock()
    activeTasks -= 1
    let release = activeTasks == 0 && closeRequested ? pdfDocument : nil
    if release != nil { pdfDocument = nil }
    lifecycleLock.unlock()
    if let release = release {
      pdf_native_document_release(release)
    }
  }

  /// Releases the native document once running work finishes; every call afterwards is a no-op.
  public func close() {
    lifecycleLock.lock()
    closeRequested = true
    let release = activeTasks == 0 ? pdfDocument : nil
    if release != nil { pdfDocument = nil }
    lifecycleLock.unlock()
    if let release = release {
      pdf_native_document_release(release)
    }
    sourceData = nil
  }

  public var isClosed: Bool {
    lifecycleLock.lock(); defer { lifecycleLock.unlock() }
    return closeRequested
  }

  /// A fresh read-only instance of the file or buffer this document was opened from.
  public func openSourceCopy() -> NSCPdfDocument? {
    if let path = sourcePath {
      return try? NSCPdf.instance.open(path, sourcePassword)
    }
    if let data = sourceData {
      return NSCPdf.instance.openRetained(data, sourcePassword)
    }
    return nil
  }

  public var units: NSCPdfUnit {
    get { config.units }
    set {
      config.units = newValue
      if let document = pdfDocument {
        pdf_native_document_set_units(document, newValue.pdfium)
      }
    }
  }

  public var pageCount: Int {
    return withDocument(0) { Int(pdf_native_document_count($0)) }
  }

  /// 0-based page that drawing ops target.
  public var currentPageIndex: Int {
    return withDocument(0) { Int(pdf_native_document_current_page($0)) }
  }

  public func setPage(_ index: Int) {
    guard index >= 0 else { return }
    withDocument(()) { pdf_native_document_set_page($0, UInt32(index)) }
  }

  public var isEncrypted: Bool {
    return withDocument(false) { pdf_native_document_is_encrypted($0) }
  }

  public var permissions: UInt32 {
    return withDocument(0) { pdf_native_document_permissions($0) }
  }

  /// Points, rotation applied; zero when out of range.
  public func pageSize(_ index: Int) -> CGSize {
    guard index >= 0 else { return .zero }
    return withDocument(.zero) { document in
      var width: Float = 0
      var height: Float = 0
      guard pdf_native_document_page_size(document, UInt32(index), &width, &height) else { return .zero }
      return CGSize(width: CGFloat(width), height: CGFloat(height))
    }
  }

  /// Degrees clockwise, or -1.
  public func pageRotation(_ index: Int) -> Int {
    guard index >= 0 else { return -1 }
    return withDocument(-1) { Int(pdf_native_document_page_rotation($0, UInt32(index))) }
  }

  public func setPageRotation(_ index: Int, _ degrees: Int) -> Bool {
    guard index >= 0 else { return false }
    return withDocument(false) { pdf_native_document_set_page_rotation($0, UInt32(index), Int32(degrees)) }
  }

  public func pageLabel(_ index: Int) -> String? {
    guard index >= 0 else { return nil }
    return withDocument(nil) { NSCPdfDocument.takeString(pdf_native_document_page_label($0, UInt32(index))) }
  }

  /// `size` nil uses the document's default size.
  public func insertPage(_ index: Int, _ size: NSCPdfPagerSize?, _ orientation: NSCPdfOrientation) -> Bool {
    guard index >= 0 else { return false }
    return withDocument(false) { document in
      if var paper = size?.pdfium {
        return pdf_native_document_insert_page(document, UInt32(index), &paper, orientation.pdfium)
      }
      return pdf_native_document_insert_page(document, UInt32(index), nil, orientation.pdfium)
    }
  }

  public func removePages(_ start: Int, _ count: Int) -> Bool {
    guard start >= 0, count > 0 else { return false }
    return withDocument(false) { pdf_native_document_remove_pages($0, UInt32(start), UInt32(count)) }
  }

  public func movePages(_ indices: [NSNumber], _ destination: Int) -> Bool {
    let values = indices.map { UInt32(truncatingIfNeeded: $0.intValue) }
    guard destination >= 0, !values.isEmpty else { return false }
    return withDocument(false) { document in
      values.withUnsafeBufferPointer { pdf_native_document_move_pages(document, $0.baseAddress, UInt($0.count), UInt32(destination)) }
    }
  }

  /// `indices` nil imports every page.
  public func importPages(_ source: NSCPdfDocument, _ indices: [NSNumber]?, _ insertAt: Int) -> Bool {
    guard insertAt >= 0 else { return false }
    let values = indices?.map { UInt32(truncatingIfNeeded: $0.intValue) }
    return withDocument(false) { document in
      source.withDocument(false) { other in
        guard let values = values else {
          return pdf_native_document_import_pages(document, other, nil, 0, UInt32(insertAt))
        }
        return values.withUnsafeBufferPointer { pdf_native_document_import_pages(document, other, $0.baseAddress, UInt($0.count), UInt32(insertAt)) }
      }
    }
  }

  public func extractPages(_ indices: [NSNumber]) -> NSCPdfDocument? {
    let values = indices.map { UInt32(truncatingIfNeeded: $0.intValue) }
    let extracted: OpaquePointer? = withDocument(nil) { document in
      values.withUnsafeBufferPointer { pdf_native_document_extract_pages(document, $0.baseAddress, UInt($0.count)) }
    }
    guard let extracted = extracted else { return nil }
    let result = NSCPdfDocument(document: extracted)
    result.units = units
    return result
  }

  /// View-space points; `.null` when nothing was drawn.
  public func lastObjectBounds() -> CGRect {
    return withDocument(.null) { document in
      var out: [Float] = [0, 0, 0, 0]
      guard pdf_native_document_last_object_bounds(document, &out) else { return .null }
      return CGRect(x: CGFloat(out[0]), y: CGFloat(out[1]), width: CGFloat(out[2]), height: CGFloat(out[3]))
    }
  }

  /// View-space x, y, width, height per line of the last text drawn.
  public func lastTextBounds() -> [NSNumber] {
    return withDocument([]) { document in
      let count = pdf_native_document_last_text_bounds(document, nil, 0)
      guard count > 0 else { return [] }
      var out = [Float](repeating: 0, count: Int(count) * 4)
      let written = pdf_native_document_last_text_bounds(document, &out, count)
      return out.prefix(Int(min(written, count)) * 4).map { NSNumber(value: $0) }
    }
  }

  public func addUriLink(_ index: Int, _ x: Float, _ y: Float, _ width: Float, _ height: Float, _ uri: String) -> Bool {
    guard index >= 0 else { return false }
    return withDocument(false) { pdf_native_document_add_uri_link($0, UInt32(index), x, y, width, height, uri) }
  }

  /// NaN marks absent target coordinates and zoom.
  public func addPageLink(_ index: Int, _ x: Float, _ y: Float, _ width: Float, _ height: Float, _ targetPage: Int, _ targetX: Float, _ targetY: Float, _ zoom: Float) -> Bool {
    guard index >= 0, targetPage >= 0 else { return false }
    return withDocument(false) { pdf_native_document_add_page_link($0, UInt32(index), x, y, width, height, UInt32(targetPage), targetX, targetY, zoom) }
  }

  public func linksJson(_ index: Int) -> String? {
    guard index >= 0 else { return nil }
    return withDocument(nil) { NSCPdfDocument.takeString(pdf_native_document_links_json($0, UInt32(index))) }
  }

  public func linkAt(_ index: Int, _ x: Float, _ y: Float) -> String? {
    guard index >= 0 else { return nil }
    return withDocument(nil) { NSCPdfDocument.takeString(pdf_native_document_link_at($0, UInt32(index), x, y)) }
  }

  public func outlineJson() -> String? {
    return withDocument(nil) { NSCPdfDocument.takeString(pdf_native_document_outline_json($0)) }
  }

  /// Pre-order items; an empty URL means none, `pages` are 0-based (-1 without a destination) and
  /// `coordinates` hold x, y, zoom per item with NaN when absent.
  public func setOutline(_ titles: [String], _ urls: [String], _ depths: [NSNumber], _ pages: [NSNumber], _ coordinates: [NSNumber], _ open: [NSNumber]) -> Bool {
    let count = titles.count
    guard urls.count == count, depths.count == count, pages.count == count, coordinates.count == count * 3, open.count == count else { return false }
    var strings: [UnsafeMutablePointer<CChar>?] = []
    strings.reserveCapacity(count * 2)
    defer { strings.forEach { free($0) } }
    var entries: [PdfNativeCOutlineEntry] = []
    entries.reserveCapacity(count)
    for i in 0..<count {
      let title = strdup(titles[i])
      let url = urls[i].isEmpty ? nil : strdup(urls[i])
      strings.append(title)
      strings.append(url)
      entries.append(PdfNativeCOutlineEntry(
        title: UnsafePointer(title),
        url: UnsafePointer(url),
        depth: UInt32(max(0, depths[i].intValue)),
        page: Int32(pages[i].intValue),
        x: coordinates[i * 3].floatValue,
        y: coordinates[i * 3 + 1].floatValue,
        zoom: coordinates[i * 3 + 2].floatValue,
        open: open[i].boolValue
      ))
    }
    return withDocument(false) { document in
      entries.withUnsafeBufferPointer { pdf_native_document_set_outline(document, $0.baseAddress, UInt($0.count)) }
    }
  }

  public func metadataJson() -> String? {
    return withDocument(nil) { NSCPdfDocument.takeString(pdf_native_document_metadata_json($0)) }
  }

  /// `key`: title, author, subject, keywords, creator, producer, creation date, modification date.
  /// Nil removes the entry.
  public func setMetadata(_ key: Int, _ value: String?) -> Bool {
    guard key >= 0 else { return false }
    return withDocument(false) { document in
      NSCPdfSaveOptions.withCString(value) { pdf_native_document_set_metadata(document, UInt32(key), $0) }
    }
  }

  public func pageText(_ index: Int) -> String? {
    guard index >= 0 else { return nil }
    return withDocument(nil) { NSCPdfDocument.takeString(pdf_native_document_page_text($0, UInt32(index))) }
  }

  public func textRange(_ index: Int, _ start: Int, _ count: Int) -> String? {
    guard index >= 0, start >= 0, count > 0 else { return nil }
    return withDocument(nil) { NSCPdfDocument.takeString(pdf_native_document_text_range($0, UInt32(index), UInt32(start), UInt32(count))) }
  }

  func charIndex(_ index: Int, _ point: CGPoint, tolerance: CGFloat) -> Int {
    return withDocument(-1) { Int(pdf_native_document_char_index_at($0, UInt32(index), Float(point.x), Float(point.y), Float(tolerance))) }
  }

  func wordRange(_ index: Int, _ charIndex: Int) -> NSRange? {
    return withDocument(nil) { document in
      var start: UInt32 = 0
      var count: UInt32 = 0
      guard pdf_native_document_word_at(document, UInt32(index), UInt32(charIndex), &start, &count) else { return nil }
      return NSRange(location: Int(start), length: Int(count))
    }
  }

  /// Line rects of a text range in view-space points.
  func textRects(_ index: Int, _ start: Int, _ count: Int, into rects: inout [CGRect]) {
    rects.removeAll(keepingCapacity: true)
    guard count > 0 else { return }
    withDocument(()) { document in
      var capacity = 16
      var buffer = [Float](repeating: 0, count: capacity * 4)
      var total = Int(pdf_native_document_text_rects(document, UInt32(index), UInt32(start), UInt32(count), &buffer, UInt(capacity)))
      if total > capacity {
        capacity = total
        buffer = [Float](repeating: 0, count: capacity * 4)
        total = Int(pdf_native_document_text_rects(document, UInt32(index), UInt32(start), UInt32(count), &buffer, UInt(capacity)))
      }
      for i in 0..<min(total, capacity) {
        rects.append(CGRect(x: CGFloat(buffer[i * 4]), y: CGFloat(buffer[i * 4 + 1]), width: CGFloat(buffer[i * 4 + 2]), height: CGFloat(buffer[i * 4 + 3])))
      }
    }
  }

  /// Searches on a background queue from 0-based `startPage`, wrapping around. `onBatch` receives
  /// packed Float32 records `[page index, pages searched, match count, (start, length, rect count,
  /// x, y, width, height...)...]` on the main queue; `onDone` receives whether it completed.
  public func search(_ query: String, _ matchCase: Bool, _ wholeWord: Bool, _ startPage: Int, _ onBatch: @escaping (NSData) -> Void, _ onDone: @escaping (Bool) -> Void) -> NSCPdfSearchTask {
    return runSearch(on: self, query, matchCase, wholeWord, startPage, onBatch: { onBatch($0 as NSData) }, onDone: onDone)
  }

  func runSearch(on target: NSCPdfDocument?, _ query: String, _ matchCase: Bool, _ wholeWord: Bool, _ startPage: Int, onBatch: @escaping (Data) -> Void, onDone: @escaping (Bool) -> Void, open: (() -> NSCPdfDocument?)? = nil) -> NSCPdfSearchTask {
    let task = NSCPdfSearchTask()
    let collector = NSCPdfSearchCollector(task: task, onBatch: onBatch)
    NSCPdfDocument.workQueue.async {
      let document = target ?? open?() ?? self
      let search = pdf_native_search_new(query, matchCase, wholeWord)
      task.attach(search)
      var completed = false
      if search != nil {
        completed = document.withDocument(false) { native in
          let context = Unmanaged.passUnretained(collector).toOpaque()
          return pdf_native_document_search(native, search, UInt32(max(0, startPage)), searchCallback, context)
        }
      } else {
        completed = true
      }
      task.detach()
      if document !== self && document !== target {
        document.close()
      }
      DispatchQueue.main.async {
        collector.flush()
        onDone(completed && !task.isCancelled)
      }
    }
    return task
  }

  /// BGRA (little-endian, premultiplied alpha first) with a white background.
  func renderTile(_ index: Int, scale: CGFloat, originX: Int, originY: Int, width: Int, height: Int, stride: Int, buffer: UnsafeMutableRawPointer, length: Int, annotations: Bool, forms: Bool) -> Bool {
    return withDocument(false) {
      pdf_native_document_render_tile($0, UInt32(index), Float(scale), Int32(originX), Int32(originY), UInt32(width), UInt32(height), UInt(stride), buffer.assumingMemoryBound(to: UInt8.self), UInt(length), annotations, forms)
    }
  }

  func renderPageImage(_ index: Int, _ width: Int, _ height: Int, _ annotations: Bool, _ forms: Bool, _ background: UIColor?) -> UIImage? {
    guard index >= 0, width > 0, height > 0 else { return nil }
    let stride = width * 4
    let length = stride * height
    guard let buffer = malloc(length) else { return nil }
    var argb: UInt32 = 0
    if let background = background {
      var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
      background.getRed(&r, green: &g, blue: &b, alpha: &a)
      argb = UInt32(a * 255) << 24 | UInt32(r * 255) << 16 | UInt32(g * 255) << 8 | UInt32(b * 255)
    }
    let opaque = background != nil
    let rendered = withDocument(false) {
      pdf_native_document_render_page($0, UInt32(index), UInt32(width), UInt32(height), UInt(stride), buffer.assumingMemoryBound(to: UInt8.self), UInt(length), annotations, forms, opaque, argb)
    }
    guard rendered else {
      free(buffer)
      return nil
    }
    guard let image = NSCPdfDocument.makeImage(buffer, width: width, height: height, premultiplied: opaque, release: { free($0) }) else { return nil }
    return UIImage(cgImage: image)
  }

  /// Takes ownership of `buffer`: `release` runs once the image is gone, or immediately on failure.
  static func makeImage(_ buffer: UnsafeMutableRawPointer, width: Int, height: Int, premultiplied: Bool = true, release: @escaping (UnsafeMutableRawPointer) -> Void) -> CGImage? {
    let box = Unmanaged.passRetained(NSCPdfReleaseBox(release))
    guard let provider = CGDataProvider(dataInfo: box.toOpaque(), data: buffer, size: width * height * 4, releaseData: { info, data, _ in
      guard let info = info else { return }
      let box = Unmanaged<NSCPdfReleaseBox>.fromOpaque(info).takeRetainedValue()
      box.release(UnsafeMutableRawPointer(mutating: data))
    }) else {
      box.release()
      release(buffer)
      return nil
    }
    let alpha: CGImageAlphaInfo = premultiplied ? .premultipliedFirst : .first
    return CGImage(
      width: width,
      height: height,
      bitsPerComponent: 8,
      bitsPerPixel: 32,
      bytesPerRow: width * 4,
      space: NSCPdfDocument.colorSpace,
      bitmapInfo: CGBitmapInfo.byteOrder32Little.union(CGBitmapInfo(rawValue: alpha.rawValue)),
      provider: provider,
      decode: nil,
      shouldInterpolate: true,
      intent: .defaultIntent
    )
  }

  static let colorSpace = CGColorSpaceCreateDeviceRGB()

  /// Whole page scaled to `width`x`height` pixels; `background` nil keeps it transparent.
  public func renderPage(_ index: Int, _ width: Int, _ height: Int, _ annotations: Bool, _ forms: Bool, _ background: UIColor?) -> UIImage? {
    return renderPageImage(index, width, height, annotations, forms, background)
  }

  public func renderPageAsync(_ index: Int, _ width: Int, _ height: Int, _ annotations: Bool, _ forms: Bool, _ background: UIColor?, _ callback: @escaping (UIImage?) -> Void) {
    NSCPdfDocument.workQueue.async {
      let image = self.renderPageImage(index, width, height, annotations, forms, background)
      DispatchQueue.main.async { callback(image) }
    }
  }

  public func saveWithOptions(_ path: String, _ options: NSCPdfSaveOptions?) throws {
    let message: String? = withDocument("Document is closed") { document in
      let save = { (pointer: UnsafePointer<PdfNativeCSaveOptions>?) in
        NSCPdfDocument.takeString(pdf_native_document_save_with_options(document, path, pointer))
      }
      return options.map { $0.withNative { save($0) } } ?? save(nil)
    }
    if let message = message {
      throw NSCPdfDocument.error(1, message)
    }
  }

  public func saveWithOptionsAsync(_ path: String, _ options: NSCPdfSaveOptions?, _ callback: @escaping (NSError?) -> Void) {
    NSCPdfDocument.workQueue.async {
      var failure: NSError?
      do {
        try self.saveWithOptions(path, options)
      } catch {
        failure = error as NSError
      }
      DispatchQueue.main.async { callback(failure) }
    }
  }

  public func output(_ options: NSCPdfSaveOptions?) throws -> NSData {
    var message: UnsafeMutablePointer<CChar>?
    let raw: UnsafeMutableRawPointer? = withDocument(nil) { document in
      let run = { (pointer: UnsafePointer<PdfNativeCSaveOptions>?) in pdf_native_document_output(document, pointer, &message) }
      return options.map { $0.withNative { run($0) } } ?? run(nil)
    }
    guard let raw = raw else {
      throw NSCPdfDocument.error(1, NSCPdfDocument.takeString(message) ?? "Document is closed")
    }
    return Unmanaged<NSData>.fromOpaque(raw).takeRetainedValue()
  }

  public func outputAsync(_ options: NSCPdfSaveOptions?, _ callback: @escaping (NSData?, NSError?) -> Void) {
    NSCPdfDocument.workQueue.async {
      var data: NSData?
      var failure: NSError?
      do {
        data = try self.output(options)
      } catch {
        failure = error as NSError
      }
      DispatchQueue.main.async { callback(data, failure) }
    }
  }
}

final class NSCPdfReleaseBox {
  let release: (UnsafeMutableRawPointer) -> Void
  init(_ release: @escaping (UnsafeMutableRawPointer) -> Void) {
    self.release = release
  }
}
