import Foundation
import MarkdownNative

/// Alternative NSString -> Rust paths, compared against the framework's default.
final class Ingress {
  let doc: OpaquePointer
  private var scratch = UnsafeMutablePointer<UniChar>.allocate(capacity: 1 << 16)
  private var scratchCapacity = 1 << 16

  init(_ doc: OpaquePointer) {
    self.doc = doc
  }

  deinit {
    scratch.deallocate()
  }

  @inline(__always) private func units(_ cf: CFString, _ n: Int) -> UnsafeMutablePointer<UniChar> {
    if n > scratchCapacity {
      scratch.deallocate()
      scratchCapacity = n
      scratch = .allocate(capacity: n)
    }
    CFStringGetCharacters(cf, CFRange(location: 0, length: n), scratch)
    return scratch
  }

  func getCharacters(_ s: NSString, _ commit: Bool) {
    let cf = s as CFString
    let n = CFStringGetLength(cf)
    mdn_append_utf16(doc, units(cf, n), n, commit)
  }

  func cStringPtr(_ s: NSString, _ commit: Bool) {
    let cf = s as CFString
    let n = CFStringGetLength(cf)
    if let p = CFStringGetCStringPtr(cf, CFStringBuiltInEncodings.UTF8.rawValue) {
      p.withMemoryRebound(to: UInt8.self, capacity: n) { mdn_append_utf8(doc, $0, n, commit) }
    } else {
      mdn_append_utf16(doc, units(cf, n), n, commit)
    }
  }

  func charactersPtr(_ s: NSString, _ commit: Bool) {
    let cf = s as CFString
    let n = CFStringGetLength(cf)
    if let p = CFStringGetCharactersPtr(cf) {
      mdn_append_utf16(doc, p, n, commit)
    } else {
      mdn_append_utf16(doc, units(cf, n), n, commit)
    }
  }

  func swiftUtf8(_ s: NSString, _ commit: Bool) {
    var str = s as String
    let done: Void? = str.utf8.withContiguousStorageIfAvailable { mdn_append_utf8(doc, $0.baseAddress, $0.count, commit) }
    if done == nil {
      str.withUTF8 { mdn_append_utf8(doc, $0.baseAddress, $0.count, commit) }
    }
  }

  func getBytesIntoSource(_ s: NSString, _ commit: Bool) {
    let cf = s as CFString
    let n = CFStringGetLength(cf)
    let dst = mdn_reserve(doc, n * 3)
    var used = 0
    if CFStringGetBytes(cf, CFRange(location: 0, length: n), CFStringBuiltInEncodings.UTF8.rawValue, 0, false, dst, n * 3, &used) == n {
      mdn_append_reserved(doc, used, commit)
    } else {
      mdn_append_utf16(doc, units(cf, n), n, commit)
    }
  }

  func utf8String(_ s: NSString, _ commit: Bool) {
    if let p = s.utf8String {
      p.withMemoryRebound(to: UInt8.self, capacity: 1) { mdn_append_utf8(doc, $0, strlen(p), commit) }
    }
  }

  func pointersThenBytes(_ s: NSString, _ commit: Bool) {
    let cf = s as CFString
    let n = CFStringGetLength(cf)
    if let p = CFStringGetCStringPtr(cf, CFStringBuiltInEncodings.UTF8.rawValue) {
      p.withMemoryRebound(to: UInt8.self, capacity: n) { mdn_append_utf8(doc, $0, n, commit) }
    } else if let p = CFStringGetCharactersPtr(cf) {
      mdn_append_utf16(doc, p, n, commit)
    } else {
      getBytesIntoSource(s, commit)
    }
  }

  func charactersPtrThenBytes(_ s: NSString, _ commit: Bool) {
    let cf = s as CFString
    if let p = CFStringGetCharactersPtr(cf) {
      mdn_append_utf16(doc, p, CFStringGetLength(cf), commit)
    } else {
      getBytesIntoSource(s, commit)
    }
  }
}
