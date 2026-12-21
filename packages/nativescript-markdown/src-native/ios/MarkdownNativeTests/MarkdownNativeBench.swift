import MarkdownNative
import UIKit
import XCTest

private final class Changed: NSObject, NSCMarkdownOpsListener {
  var at = [Int]()
  func onContent(_ at: Int) { self.at.append(at) }
}

/// Runs only with MDN_BENCH=1 (TEST_RUNNER_MDN_BENCH=1 for xcodebuild).
final class MarkdownNativeBench: XCTestCase {
  override func setUpWithError() throws {
    try XCTSkipUnless(ProcessInfo.processInfo.environment["MDN_BENCH"] == "1")
    pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0)
  }

  private func nsPer(_ n: Int, _ body: () -> Void) -> Double {
    let t = now()
    body()
    return Double(now() - t) / Double(n)
  }

  func testCallFloor() {
    let doc = NSCMarkdownDocument()
    let h = doc.handle
    let n = 5_000_000
    var noop = Double.greatestFiniteMagnitude
    var length = Double.greatestFiniteMagnitude
    var flush = Double.greatestFiniteMagnitude
    for _ in 0..<5 {
      noop = min(noop, nsPer(n) { for _ in 0..<n { mdn_bench_noop(h) } })
      length = min(length, nsPer(n) { for _ in 0..<n { _ = mdn_length(h) } })
      flush = min(flush, nsPer(n) { for _ in 0..<n { _ = mdn_flush(h) } })
    }
    let swiftFlush = nsPer(n) { for _ in 0..<n { doc.flush() } }
    report("== Call floor (ns/call) ==")
    report(String(format: "mdn_bench_noop          %6.1f", noop))
    report(String(format: "mdn_length              %6.1f", length))
    report(String(format: "mdn_flush (no changes)  %6.1f", flush))
    report(String(format: "doc.flush() (no changes)%6.1f", swiftFlush))
  }

  func testIngress() {
    let emoji = Array(Corpus(seed: 0, bytes: 8192, kind: 2).text.utf16)
    let ascii = Array(Corpus(seed: 9, bytes: 16384).text.utf16.filter { $0 < 128 })
    let inputs: [(String, NSString)] = [
      ("ascii 8", jsString("token xy")),
      ("emoji 8", jsString("ok 🚀✅ go")),
      ("ascii 512", jsString(Array(ascii[0..<512]))),
      ("emoji 512", jsString(Array(emoji[0..<512]))),
      ("ascii 4K", jsString(Array(ascii[0..<4096]))),
      ("emoji 4K", jsString(Array(emoji[0..<4096]))),
    ]
    let doc = NSCMarkdownDocument()
    let ing = Ingress(doc.handle)
    let variants: [(String, (NSString) -> Void)] = [
      ("framework default", { doc.appendDeferred($0) }),
      ("CFStringGetCStringPtr", { ing.cStringPtr($0, false) }),
      ("CFStringGetCharactersPtr", { ing.charactersPtr($0, false) }),
      ("getCharacters -> utf16", { ing.getCharacters($0, false) }),
      ("String.utf8 contiguous", { ing.swiftUtf8($0, false) }),
      ("CFStringGetBytes -> src", { ing.getBytesIntoSource($0, false) }),
      ("ptrs then GetBytes", { ing.pointersThenBytes($0, false) }),
      ("charsPtr then GetBytes", { ing.charactersPtrThenBytes($0, false) }),
      ("-UTF8String", { ing.utf8String($0, false) }),
    ]
    report("== String ingress, append only, no parse (ns/call) ==")
    let cf = inputs.map { ($0.0, CFStringGetCStringPtr($0.1 as CFString, CFStringBuiltInEncodings.UTF8.rawValue) != nil, CFStringGetCharactersPtr($0.1 as CFString) != nil) }
    report("backing: " + cf.map { "\($0.0): cstr=\($0.1 ? "y" : "n") chars=\($0.2 ? "y" : "n")" }.joined(separator: ", "))
    report("variant".padding(toLength: 26, withPad: " ", startingAt: 0) + inputs.map { $0.0.leftPad(11) }.joined())
    var best = [[Double]](repeating: [Double](repeating: .greatestFiniteMagnitude, count: inputs.count), count: variants.count)
    for (col, (_, s)) in inputs.enumerated() {
      let len = s.length
      let n = len > 100 ? 4_000 : 200_000
      let batch = max(1, 65536 / len)
      for _ in 0..<15 {
        for (row, (_, f)) in variants.enumerated() {
          mdn_clear(doc.handle)
          let v = nsPer(n) {
            var k = 0
            for _ in 0..<n {
              f(s)
              k += 1
              if k == batch {
                mdn_clear(doc.handle)
                k = 0
              }
            }
          }
          best[row][col] = min(best[row][col], v)
        }
      }
    }
    for (row, (name, _)) in variants.enumerated() {
      report(name.padding(toLength: 26, withPad: " ", startingAt: 0) + best[row].map { String(format: "%11.1f", $0) }.joined())
    }
  }

  private func stream(_ name: String, _ c: Corpus, batched: Bool = false) {
    let theme = NSCMarkdownTheme()
    let toks = c.tokens.map(jsString)
    for pass in 0..<2 {
      let doc = NSCMarkdownDocument()
      let h = doc.handle
      let frames = toks.count / 4 + 1
      var append = [UInt64](repeating: 0, count: frames)
      var flush = [UInt64](repeating: 0, count: frames)
      var decode = [UInt64](repeating: 0, count: frames)
      var spans = [UInt64](repeating: 0, count: frames)
      var frame = 0
      var frameAppend: UInt64 = 0
      let changed = Changed()
      let start = now()
      for (i, t) in toks.enumerated() {
        let last = i % 4 == 3 || i == toks.count - 1
        let a = now()
        if batched && !last {
          doc.appendDeferred(t)
        } else {
          doc.append(t)
        }
        frameAppend += now() - a
        if last {
          let f0 = now()
          let n = doc.length
          doc.setWindow(Int32(max(0, n - 40)), -1)
          let r = mdn_flush(h)
          let f1 = now()
          changed.at.removeAll(keepingCapacity: true)
          if r.len > 0 {
            doc.reader.apply(UnsafeRawPointer(r.data!), length: r.len, listener: changed)
          }
          let f2 = now()
          for k in changed.at {
            let b = doc.reader.block(k)
            _ = NSCMarkdownSpans.render(b, theme: theme)
          }
          let f3 = now()
          append[frame] = frameAppend
          flush[frame] = f1 - f0
          decode[frame] = f2 - f1
          spans[frame] = f3 - f2
          frameAppend = 0
          frame += 1
        }
      }
      doc.finish()
      doc.flush()
      let total = now() - start
      if pass == 1 {
        let a = Array(append[0..<frame])
        let f = Array(flush[0..<frame])
        let d = Array(decode[0..<frame])
        let s = Array(spans[0..<frame])
        let all = (0..<frame).map { a[$0] + f[$0] + d[$0] + s[$0] }
        report("== Streaming: \(name), \(toks.count) tokens, 4 tokens/frame\(batched ? " (3 deferred + 1 committing append)" : ""), window = last 40 blocks ==")
        report("per frame (µs)           p50      p99      max")
        for (label, v) in [("append x4 (+parse)", a), ("native flush", f), ("swift decode", d), ("attributed strings", s), ("frame total", all)] {
          report(label.padding(toLength: 20, withPad: " ", startingAt: 0) + String(format: "%8.1f %8.1f %8.1f", percentile(v, 0.5), percentile(v, 0.99), percentile(v, 1)))
        }
        let perAppend = Double(a.reduce(0, +)) / Double(toks.count)
        report(String(format: "per append call %.0f ns mean; session %.0f ms, %d blocks", perAppend, Double(total) / 1e6, doc.length))
      }
    }
  }

  func testStreaming() {
    let chat = Corpus(seed: 5, bytes: 1 << 20)
    stream("chat 1 MB", chat)
    stream("chat 1 MB", chat, batched: true)
    stream("512 KB code block", Corpus(seed: 0, bytes: 512 << 10, kind: 1))
  }

  func testLoad() {
    let theme = NSCMarkdownTheme()
    report("== Full load (descriptors only) + 40-block window ==")
    for mb in [1, 10, 50] {
      let c = Corpus(seed: 42, bytes: mb << 20)
      let utf8 = c.text.utf8.count
      let text = jsString(c.text)
      let doc = NSCMarkdownDocument()
      doc.setWindow(0, 0)
      var best = UInt64.max
      for _ in 0..<3 {
        let t = now()
        doc.setText(text, finished: true)
        best = min(best, now() - t)
      }
      var raw = UInt64.max
      var bytes = c.text
      bytes.withUTF8 { u in
        for _ in 0..<3 {
          let t = now()
          mdn_set_text_utf8(doc.handle, u.baseAddress, u.count, true)
          raw = min(raw, now() - t)
        }
      }
      let t0 = now()
      doc.flush()
      let headers = now() - t0
      let mid = Int32(doc.length / 2)
      doc.setWindow(mid, mid + 40)
      let t1 = now()
      doc.flush()
      let t2 = now()
      for i in Int(mid)..<Int(mid) + 40 { _ = doc.render(i, theme: theme) }
      let t3 = now()
      report(String(format: "%3d MB  setText(NSString) %7.1f ms (%5.0f MB/s)  utf8 direct %7.1f ms (%5.0f MB/s)  %7d blocks  headers->swift %6.1f ms  window flush+decode %6.0f µs  attributed %6.0f µs",
                    mb, Double(best) / 1e6, Double(utf8) / 1e6 / (Double(best) / 1e9), Double(raw) / 1e6, Double(utf8) / 1e6 / (Double(raw) / 1e9),
                    doc.length, Double(headers) / 1e6, Double(t2 - t1) / 1e3, Double(t3 - t2) / 1e3))
    }
  }

  func testDecodeEncodings() {
    let c = Corpus(seed: 42, bytes: 10 << 20)
    let text = jsString(c.text)
    report("== Decode 400 blocks of content: UTF-16 vs UTF-8 wire text ==")
    for (label, flags) in [("utf16", Int32(0)), ("utf8", NSCMarkdownDocument.flagUtf8)] {
      var best = UInt64.max
      var bytes = 0
      for _ in 0..<5 {
        let doc = NSCMarkdownDocument(extensions: -1, flags: flags)
        doc.setWindow(0, 0)
        doc.setText(text, finished: true)
        doc.flush()
        let mid = Int32(doc.length / 2)
        doc.setWindow(mid, mid + 400)
        let r = mdn_flush(doc.handle)
        let t = now()
        doc.reader.apply(UnsafeRawPointer(r.data!), length: r.len, listener: nil)
        best = min(best, now() - t)
        bytes = r.len
      }
      report(String(format: "%@ decode %7.0f µs  (%d KB)", label, Double(best) / 1e3, bytes / 1024))
    }
  }
}

private extension String {
  func leftPad(_ n: Int) -> String {
    count >= n ? self : String(repeating: " ", count: n - count) + self
  }
}
