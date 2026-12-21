import Foundation
import MarkdownNative

@inline(__always) func now() -> UInt64 {
  clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
}

/// NSString built the way the NativeScript runtime bridges a JS string: Latin-1 bytes for
/// one-byte strings, UTF-16 characters otherwise.
func jsString(_ units: [UInt16]) -> NSString {
  if units.allSatisfy({ $0 <= 0xFF }) {
    let bytes = units.map { UInt8($0) }
    return NSString(bytes: bytes, length: bytes.count, encoding: String.Encoding.isoLatin1.rawValue)!
  }
  return NSString(characters: units, length: units.count)
}

func jsString(_ s: String) -> NSString {
  jsString(Array(s.utf16))
}

struct Corpus {
  let text: String
  let tokens: [String]

  /// kind 0 chat corpus, 1 one long code block, 2 emoji-heavy prose.
  init(seed: UInt64, bytes: Int, kind: Int32 = 0, tokenSeed: UInt64 = 11) {
    let b = mdn_bench_corpus(seed, bytes, kind)
    let buf = UnsafeBufferPointer(start: b.data, count: b.len)
    text = String(decoding: buf, as: UTF8.self)
    let t = mdn_bench_tokens(b.data, b.len, tokenSeed)
    let n = t.len / 4
    var toks = [String]()
    toks.reserveCapacity(n)
    var start = 0
    UnsafeRawPointer(t.data!).withMemoryRebound(to: UInt32.self, capacity: n) { ends in
      for i in 0..<n {
        let end = Int(ends[i])
        toks.append(String(decoding: UnsafeBufferPointer(rebasing: buf[start..<end]), as: UTF8.self))
        start = end
      }
    }
    mdn_bench_free(t)
    mdn_bench_free(b)
    tokens = toks
  }

  static func tokens(_ text: String, seed: UInt64) -> [String] {
    var bytes = Array(text.utf8)
    let t = bytes.withUnsafeMutableBufferPointer { mdn_bench_tokens($0.baseAddress, $0.count, seed) }
    let n = t.len / 4
    var toks = [String]()
    var start = 0
    UnsafeRawPointer(t.data!).withMemoryRebound(to: UInt32.self, capacity: n) { ends in
      for i in 0..<n {
        let end = Int(ends[i])
        toks.append(String(decoding: bytes[start..<end], as: UTF8.self))
        start = end
      }
    }
    mdn_bench_free(t)
    return toks
  }
}

struct Snapshot: Equatable {
  var kind, level, flags, size, lines: Int32
  var containers: [Int32]
  var text: String?
  var runs: [Int32]
  var urls: [String]
  var titles: [String]
  var lang: String?
  var aligns: [UInt8]
  var cells: [Int32]

  init(_ b: NSCMarkdownBlock) {
    kind = b.kind
    level = b.level
    flags = b.flags
    size = b.size
    lines = b.lines
    containers = b.containers
    let c = b.content
    text = c.map { $0.text as String }
    runs = c?.runs ?? []
    urls = c?.urls.map { $0 as String } ?? []
    titles = c?.titles.map { $0 as String } ?? []
    lang = c?.lang.map { $0 as String }
    aligns = c?.table?.aligns ?? []
    cells = c?.table?.cells ?? []
  }
}

func snapshot(_ doc: NSCMarkdownDocument) -> [Snapshot] {
  doc.blocks.map(Snapshot.init)
}

func percentile(_ v: [UInt64], _ p: Double) -> Double {
  let s = v.sorted()
  return Double(s[Int(Double(s.count - 1) * p)]) / 1000
}

func report(_ line: String) {
  print("MDBENCH " + line)
}
