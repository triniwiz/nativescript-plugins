import Foundation
import CoreGraphics

@objcMembers
public final class NSCMarkdownTable: NSObject {
  public let aligns: [UInt8]
  public let headRows: Int32
  public let rows: Int32
  /// row, col, start, end per cell.
  public let cells: [Int32]

  init(aligns: [UInt8], headRows: Int32, rows: Int32, cells: [Int32]) {
    self.aligns = aligns
    self.headRows = headRows
    self.rows = rows
    self.cells = cells
  }
}

@objcMembers
public final class NSCMarkdownContent: NSObject {
  let mutableText: NSMutableString
  public var text: NSString { mutableText }
  /// start, end, style, payload per run, in the document's text units.
  public internal(set) var runs: [Int32]
  public internal(set) var urls: [NSString]
  public internal(set) var titles: [NSString]
  public let lang: NSString?
  public let table: NSCMarkdownTable?
  /// Length of `text` in the stream's units: UTF-8 bytes or UTF-16 units.
  var units = 0

  init(text: NSMutableString, runs: [Int32], urls: [NSString], titles: [NSString], lang: NSString?, table: NSCMarkdownTable?) {
    self.mutableText = text
    self.runs = runs
    self.urls = urls
    self.titles = titles
    self.lang = lang
    self.table = table
  }
}

@objcMembers
public final class NSCMarkdownBlock: NSObject {
  public internal(set) var id: Int32
  public internal(set) var kind: Int32
  public internal(set) var level: Int32
  public internal(set) var flags: Int32
  public internal(set) var size: Int32
  public internal(set) var lines: Int32
  /// kind | flags << 8 | depth << 16, then number, per container.
  public internal(set) var containers: [Int32] = []
  public internal(set) var content: NSCMarkdownContent?
  public var rendered: NSAttributedString?
  /// Text and run index from which `rendered` no longer matches `content`; 0 means all of it.
  public internal(set) var staleText = 0
  public internal(set) var staleRuns = 0
  /// Where `rendered` attributes stop matching: the first changed run, old or new, or `staleText`.
  public internal(set) var staleFrom = 0
  /// Starts of the spoilers shown so far.
  public internal(set) var revealed = Set<Int>()
  /// Bumped whenever the header or content changes.
  public internal(set) var revision = 0
  /// Where `rendered` will differ after the latest append, or -1.
  var patchFrom = -1
  var measuredHeight: CGFloat = 0
  var measuredWidth: CGFloat = -1
  var measuredRevision = -1
  var measuredTheme = -1
  var layout: AnyObject?

  init(id: Int32, kind: Int32, level: Int32, flags: Int32, size: Int32, lines: Int32) {
    self.id = id
    self.kind = kind
    self.level = level
    self.flags = flags
    self.size = size
    self.lines = lines
  }
}

@objc(NSCMarkdownOpsListener)
public protocol NSCMarkdownOpsListener: AnyObject {
  @objc optional func onReset()
  @objc optional func onInserted(_ at: Int, count: Int)
  @objc optional func onRemoved(_ at: Int, count: Int)
  @objc optional func onHeaderChanged(_ at: Int)
  @objc optional func onContent(_ at: Int)
  /// Content kept its first `keep` units and changed after them.
  @objc optional func onAppended(_ at: Int, keep: Int)
}

private let opReset = UInt8(NSCMarkdownOp.reset.rawValue)
private let opInsert = UInt8(NSCMarkdownOp.insert.rawValue)
private let opRemove = UInt8(NSCMarkdownOp.remove.rawValue)
private let opUpdate = UInt8(NSCMarkdownOp.update.rawValue)
private let opContent = UInt8(NSCMarkdownOp.content.rawValue)
private let opAppend = UInt8(NSCMarkdownOp.append.rawValue)

@objcMembers
public final class NSCMarkdownOpsReader: NSObject {
  public private(set) var blocks: [NSCMarkdownBlock] = []
  public let utf8: Bool

  public init(utf8: Bool) {
    self.utf8 = utf8
  }

  public var count: Int { blocks.count }

  public func block(_ index: Int) -> NSCMarkdownBlock { blocks[index] }

  /// Applies `length` bytes of a flush; the bytes are read in place.
  public func apply(_ bytes: UnsafeRawPointer, length: Int, listener: NSCMarkdownOpsListener?) {
    var c = Cursor(b: bytes, utf8: utf8)
    while c.p < length {
      let op = c.b.load(fromByteOffset: c.p, as: UInt8.self)
      c.p += 4
      switch op {
      case opReset:
        blocks.removeAll(keepingCapacity: true)
        listener?.onReset?()
      case opInsert:
        let at = c.int()
        let n = c.int()
        var items = [NSCMarkdownBlock]()
        items.reserveCapacity(n)
        for _ in 0..<n {
          items.append(c.header())
        }
        if at == blocks.count {
          blocks.append(contentsOf: items)
        } else {
          blocks.insert(contentsOf: items, at: at)
        }
        listener?.onInserted?(at, count: n)
      case opRemove:
        let at = c.int()
        let n = c.int()
        blocks.removeSubrange(at..<at + n)
        listener?.onRemoved?(at, count: n)
      case opUpdate:
        let at = c.int()
        let id = c.i32(0)
        let old = blocks[at]
        if old.id != id {
          blocks[at] = c.header()
        } else {
          let kind = Int32(c.b.load(fromByteOffset: c.p + 4, as: UInt8.self))
          let level = Int32(c.b.load(fromByteOffset: c.p + 5, as: UInt8.self))
          let flags = Int32(c.b.loadUnaligned(fromByteOffset: c.p + 6, as: UInt16.self))
          if kind != old.kind || level != old.level || (flags ^ old.flags) & ~1 != 0 {
            old.revision += 1
            old.patchFrom = -1
          }
          old.kind = kind
          old.level = level
          old.flags = flags
          old.size = c.i32(8)
          old.lines = c.i32(12)
          c.p += 16
        }
        listener?.onHeaderChanged?(at)
      case opContent:
        let at = c.int()
        c.p += 4
        let nc = c.int()
        let containers = c.ints(nc * 2)
        let content = c.content()
        let block = blocks[at]
        block.containers = containers
        block.content = content
        block.rendered = nil
        block.staleText = 0
        block.staleRuns = 0
        block.staleFrom = 0
        block.revision += 1
        block.patchFrom = -1
        listener?.onContent?(at)
      case opAppend:
        let at = c.int()
        c.p += 4
        let block = blocks[at]
        guard let content = block.content else { preconditionFailure("append without content at \(at)") }
        let keepUnits = c.int()
        let keepRuns = c.int()
        let keepLinks = c.int()
        let t = content.mutableText
        let keep = utf8 ? charIndex(t, total: content.units, bytes: keepUnits) : keepUnits
        t.deleteCharacters(in: NSRange(location: keep, length: t.length - keep))
        content.units = keepUnits + Int(c.i32(0))
        t.append(c.text() as String)
        let oldRun = keepRuns * 4 < content.runs.count ? Int(content.runs[keepRuns * 4]) : Int.max
        content.runs.removeSubrange((keepRuns * 4)...)
        content.runs.append(contentsOf: c.ints(c.int() * 4))
        let newRun = keepRuns * 4 < content.runs.count ? Int(content.runs[keepRuns * 4]) : Int.max
        let from = min(keep, oldRun, newRun)
        let nl = c.int()
        content.urls.removeSubrange(keepLinks...)
        content.titles.removeSubrange(keepLinks...)
        for _ in 0..<nl {
          content.urls.append(c.text())
          content.titles.append(c.text())
        }
        let fresh = block.staleText == Int.max
        block.staleText = min(block.staleText, keep)
        block.staleRuns = min(block.staleRuns, keepRuns)
        block.staleFrom = fresh ? from : min(block.staleFrom, from)
        block.revision += 1
        block.patchFrom = fresh ? from : -1
        if let on = listener?.onAppended { on(at, keep) } else { listener?.onContent?(at) }
      default:
        preconditionFailure("bad op \(op) at \(c.p - 4)")
      }
    }
  }
}

private let empty: NSString = ""

/// UTF-8 offset `bytes` -> UTF-16 index in `s`, which is `total` bytes long; walks back from the end.
private func charIndex(_ s: NSString, total: Int, bytes: Int) -> Int {
  var n = total
  var i = s.length
  while i > 0 && n > bytes {
    i -= 1
    let u = s.character(at: i)
    if u < 0x80 { n -= 1 } else if u < 0x800 { n -= 2 } else if u & 0xFC00 == 0xDC00 { n -= 4; i -= 1 } else { n -= 3 }
  }
  return i
}

private struct Cursor {
  let b: UnsafeRawPointer
  let utf8: Bool
  var p = 0

  init(b: UnsafeRawPointer, utf8: Bool) {
    self.b = b
    self.utf8 = utf8
  }

  @inline(__always) func i32(_ off: Int) -> Int32 {
    b.loadUnaligned(fromByteOffset: p + off, as: Int32.self)
  }

  @inline(__always) mutating func int() -> Int {
    let v = Int(b.loadUnaligned(fromByteOffset: p, as: UInt32.self))
    p += 4
    return v
  }

  @inline(__always) mutating func ints(_ n: Int) -> [Int32] {
    if n == 0 { return [] }
    let src = b + p
    p += n * 4
    return [Int32](unsafeUninitializedCapacity: n) { buf, count in
      UnsafeMutableRawPointer(buf.baseAddress!).copyMemory(from: src, byteCount: n * 4)
      count = n
    }
  }

  mutating func header() -> NSCMarkdownBlock {
    let h = NSCMarkdownBlock(
      id: i32(0),
      kind: Int32(b.load(fromByteOffset: p + 4, as: UInt8.self)),
      level: Int32(b.load(fromByteOffset: p + 5, as: UInt8.self)),
      flags: Int32(b.loadUnaligned(fromByteOffset: p + 6, as: UInt16.self)),
      size: i32(8),
      lines: i32(12)
    )
    p += 16
    return h
  }

  mutating func text() -> NSString {
    let n = int()
    if n == 0 { return empty }
    let s: CFString
    if utf8 {
      s = CFStringCreateWithBytes(nil, (b + p).assumingMemoryBound(to: UInt8.self), n, CFStringBuiltInEncodings.UTF8.rawValue, false)
      p += n
    } else {
      s = CFStringCreateWithCharacters(nil, (b + p).assumingMemoryBound(to: UniChar.self), n)
      p += n * 2
    }
    p = (p + 3) & ~3
    return s as NSString
  }

  mutating func content() -> NSCMarkdownContent {
    let units = Int(i32(0))
    let text = NSMutableString(string: text() as String)
    let runs = ints(int() * 4)
    let nl = int()
    var urls = [NSString]()
    var titles = [NSString]()
    if nl > 0 {
      urls.reserveCapacity(nl)
      titles.reserveCapacity(nl)
      for _ in 0..<nl {
        urls.append(self.text())
        titles.append(self.text())
      }
    }
    let lang = self.text()
    let cols = int()
    var table: NSCMarkdownTable?
    if cols > 0 {
      let head = i32(0)
      let rows = i32(4)
      p += 8
      let aligns = [UInt8](UnsafeRawBufferPointer(start: b + p, count: cols))
      p = (p + cols + 3) & ~3
      let cells = ints(int() * 4)
      table = NSCMarkdownTable(aligns: aligns, headRows: head, rows: rows, cells: cells)
    }
    let content = NSCMarkdownContent(text: text, runs: runs, urls: urls, titles: titles, lang: lang.length == 0 ? nil : lang, table: table)
    content.units = units
    return content
  }
}
