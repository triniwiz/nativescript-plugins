import Foundation

@objcMembers
public final class NSCMarkdownDocument: NSObject {
  public static let flagNoRepair: Int32 = 1
  public static let flagUtf8: Int32 = 2
  public static let flagSingleThread: Int32 = 4

  public let handle: OpaquePointer
  public let reader: NSCMarkdownOpsReader
  private var scratch: UnsafeMutablePointer<UniChar>
  private var scratchCapacity = 256

  /// `extensions < 0` selects the default set; `flags` combines the `flag*` constants.
  public init(extensions: Int32, flags: Int32) {
    handle = mdn_create(extensions, flags)
    reader = NSCMarkdownOpsReader(utf8: flags & NSCMarkdownDocument.flagUtf8 != 0)
    scratch = .allocate(capacity: scratchCapacity)
  }

  public override convenience init() {
    self.init(extensions: -1, flags: 0)
  }

  deinit {
    mdn_destroy(handle)
    scratch.deallocate()
  }

  public var blocks: [NSCMarkdownBlock] { reader.blocks }

  public var length: Int { Int(mdn_length(handle)) }

  public func append(_ chunk: NSString) {
    ingest(chunk, commit: true)
  }

  /// Appends without parsing; call `commit` once a batch is in.
  public func appendDeferred(_ chunk: NSString) {
    ingest(chunk, commit: false)
  }

  public func commit() {
    mdn_commit(handle)
  }

  public func finish() {
    mdn_finish(handle)
  }

  public func clear() {
    mdn_clear(handle)
  }

  public func setText(_ text: NSString, finished: Bool) {
    let cf = text as CFString
    let n = CFStringGetLength(cf)
    if let p = CFStringGetCStringPtr(cf, CFStringBuiltInEncodings.UTF8.rawValue) {
      p.withMemoryRebound(to: UInt8.self, capacity: n) { mdn_set_text_utf8(handle, $0, n, finished) }
    } else if let p = CFStringGetCharactersPtr(cf) {
      mdn_set_text_utf16(handle, p, n, finished)
    } else {
      let buf = UnsafeMutablePointer<UniChar>.allocate(capacity: max(n, 1))
      CFStringGetCharacters(cf, CFRange(location: 0, length: n), buf)
      mdn_set_text_utf16(handle, buf, n, finished)
      buf.deallocate()
    }
  }

  /// `last < 0` follows the end of the document.
  public func setWindow(_ first: Int32, _ last: Int32) {
    mdn_set_window(handle, first, last)
  }

  /// Pulls pending ops into `blocks`; returns the number of bytes read.
  @discardableResult
  public func flush(_ listener: NSCMarkdownOpsListener?) -> Int {
    let r = mdn_flush(handle)
    if r.len == 0 { return 0 }
    reader.apply(UnsafeRawPointer(r.data), length: Int(r.len), listener: listener)
    return Int(r.len)
  }

  @discardableResult
  public func flush() -> Int {
    flush(nil)
  }

  /// Styled text for `blocks[index]`, cached and patched in place as its content grows.
  public func render(_ index: Int, theme: NSCMarkdownTheme) -> NSAttributedString {
    NSCMarkdownSpans.render(reader.blocks[index], theme: theme)
  }

  @inline(__always)
  private func ingest(_ s: NSString, commit: Bool) {
    let cf = s as CFString
    let n = CFStringGetLength(cf)
    if let p = CFStringGetCharactersPtr(cf) {
      mdn_append_utf16(handle, p, n, commit)
      return
    }
    let max = n * 3
    var used = 0
    let dst = mdn_reserve(handle, max)
    if CFStringGetBytes(cf, CFRange(location: 0, length: n), CFStringBuiltInEncodings.UTF8.rawValue, 0, false, dst, max, &used) == n {
      mdn_append_reserved(handle, used, commit)
      return
    }
    if n > scratchCapacity {
      scratch.deallocate()
      scratchCapacity = Swift.max(n, scratchCapacity * 2)
      scratch = .allocate(capacity: scratchCapacity)
    }
    CFStringGetCharacters(cf, CFRange(location: 0, length: n), scratch)
    mdn_append_utf16(handle, scratch, n, commit)
  }
}
