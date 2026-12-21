@testable import MarkdownNative
import UIKit
import XCTest

final class MarkdownNativeTests: XCTestCase {
  private func streamed(_ tokens: [NSString], flags: Int32, frame: Int, append: (NSCMarkdownDocument, NSString) -> Void) -> [Snapshot] {
    let doc = NSCMarkdownDocument(extensions: -1, flags: flags)
    for (i, t) in tokens.enumerated() {
      append(doc, t)
      if i % frame == frame - 1 {
        doc.flush()
        XCTAssertEqual(doc.blocks.count, doc.length)
      }
    }
    doc.finish()
    doc.flush()
    return snapshot(doc)
  }

  private func oneShot(_ text: NSString, flags: Int32) -> [Snapshot] {
    let doc = NSCMarkdownDocument(extensions: -1, flags: flags)
    doc.setText(text, finished: true)
    doc.flush()
    return snapshot(doc)
  }

  func testStreamEqualsOneShot() {
    for (kind, bytes) in [(Int32(0), 256 << 10), (2, 16 << 10), (1, 32 << 10)] {
      let c = Corpus(seed: 7, bytes: bytes, kind: kind)
      let tokens = c.tokens.map(jsString)
      for flags in [Int32(0), NSCMarkdownDocument.flagUtf8] {
        let expected = oneShot(jsString(c.text), flags: flags)
        XCTAssertFalse(expected.isEmpty)
        for frame in [1, 4] {
          let got = streamed(tokens, flags: flags, frame: frame) { $0.append($1) }
          XCTAssertEqual(got.count, expected.count, "kind \(kind) flags \(flags) frame \(frame)")
          XCTAssertTrue(got == expected, "kind \(kind) flags \(flags) frame \(frame)")
        }
      }
    }
  }

  func testRenderPatchesGrowingBlocks() {
    let theme = NSCMarkdownTheme()
    var para = ""
    while para.utf8.count < 24_000 {
      para += "Great question 🚀✅ — here's **the plan** 💡: ship [it](https://x.y) *now* `code` 🔥👍 "
    }
    let code = "```rust\n" + String(repeating: "let v = compute(&input, 42).expect(\"ok\"); // ü 🚀\n", count: 120) + "```\n"
    for text in [para + "\n", "# Title\n\n" + para + "\n\nafter\n", code] {
      for flags in [Int32(0)] {
        let doc = NSCMarkdownDocument(extensions: -1, flags: flags)
        for (i, t) in Corpus.tokens(text, seed: 5).enumerated() {
          doc.append(jsString(t))
          if i % 3 == 0 {
            doc.flush()
            for k in 0..<doc.blocks.count { _ = doc.render(k, theme: theme) }
          }
        }
        doc.finish()
        doc.flush()
        let ref = NSCMarkdownDocument(extensions: -1, flags: flags)
        ref.setText(jsString(text), finished: true)
        ref.flush()
        XCTAssertEqual(doc.blocks.count, ref.blocks.count)
        for k in 0..<min(doc.blocks.count, ref.blocks.count) {
          let got = doc.render(k, theme: theme)
          let want = NSCMarkdownSpans.build(ref.blocks[k], theme: theme)
          XCTAssertTrue(got.isEqual(to: want), "block \(k) flags \(flags)")
        }
      }
    }
  }

  func testIngressVariantsMatch() {
    let c = Corpus(seed: 3, bytes: 64 << 10)
    let tokens = c.tokens.map(jsString) + [jsString("é ü 中文 🙂"), NSString(characters: [0x61, 0xD800, 0x62], length: 3)]
    let text = jsString(c.text + "é ü 中文 🙂a\u{FFFD}b")
    let expected = oneShot(text, flags: 0)
    let variants: [(String, (Ingress, NSString) -> Void)] = [
      ("getCharacters", { $0.getCharacters($1, false) }),
      ("cStringPtr", { $0.cStringPtr($1, false) }),
      ("charactersPtr", { $0.charactersPtr($1, false) }),
      ("swiftUtf8", { $0.swiftUtf8($1, false) }),
      ("getBytesIntoSource", { $0.getBytesIntoSource($1, false) }),
      ("pointersThenBytes", { $0.pointersThenBytes($1, false) }),
    ]
    for (name, f) in variants {
      let doc = NSCMarkdownDocument()
      let ing = Ingress(doc.handle)
      for t in tokens { f(ing, t) }
      doc.finish()
      doc.flush()
      XCTAssertTrue(snapshot(doc) == expected, name)
    }
    let doc = NSCMarkdownDocument()
    for t in tokens { doc.appendDeferred(t) }
    doc.finish()
    doc.flush()
    XCTAssertTrue(snapshot(doc) == expected, "default")
  }

  func testWindowAndUpdates() {
    let doc = NSCMarkdownDocument()
    doc.setWindow(0, 0)
    doc.setText(jsString(Corpus(seed: 9, bytes: 64 << 10).text), finished: true)
    doc.flush()
    XCTAssertGreaterThan(doc.blocks.count, 40)
    XCTAssertTrue(doc.blocks.allSatisfy { $0.content == nil })
    doc.setWindow(10, 20)
    doc.flush()
    for (i, b) in doc.blocks.enumerated() {
      XCTAssertEqual(b.content != nil, (10..<20).contains(i))
    }
    doc.clear()
    doc.flush()
    XCTAssertEqual(doc.blocks.count, 0)
  }

  func testSpans() {
    let doc = NSCMarkdownDocument()
    doc.setText("# Title\n\nSome **bold** and *it* and `code` with [link](https://x.y) ~~gone~~ H~2~O 🙂 x^2^.\n\n```swift\nlet a = 1\n```\n", finished: true)
    doc.flush()
    let theme = NSCMarkdownTheme()
    let h = doc.render(0, theme: theme)
    XCTAssertEqual(h.string, "Title")
    let hf = h.attribute(.font, at: 0, effectiveRange: nil) as! UIFont
    XCTAssertEqual(hf.pointSize, theme.font.pointSize * 1.75, accuracy: 0.01)
    XCTAssertTrue(hf.fontDescriptor.symbolicTraits.contains(.traitBold))

    let p = doc.render(1, theme: theme)
    let s = p.string as NSString
    let bold = p.attribute(.font, at: s.range(of: "bold").location, effectiveRange: nil) as! UIFont
    XCTAssertTrue(bold.fontDescriptor.symbolicTraits.contains(.traitBold))
    let it = p.attribute(.font, at: s.range(of: "it").location, effectiveRange: nil) as! UIFont
    XCTAssertTrue(it.fontDescriptor.symbolicTraits.contains(.traitItalic))
    let code = s.range(of: "code")
    XCTAssertNotNil(p.attribute(.backgroundColor, at: code.location, effectiveRange: nil))
    let link = p.attribute(tapKey, at: s.range(of: "link").location, effectiveRange: nil) as? String
    XCTAssertEqual(link, "https://x.y")
    XCTAssertNotNil(p.attribute(.strikethroughStyle, at: s.range(of: "gone").location, effectiveRange: nil))
    XCTAssertNil(p.attribute(.backgroundColor, at: s.range(of: "🙂").location, effectiveRange: nil))
    XCTAssertTrue(doc.render(1, theme: theme) === p)

    let c = doc.render(2, theme: theme)
    let cf = c.attribute(.font, at: 0, effectiveRange: nil) as! UIFont
    XCTAssertTrue(cf.fontDescriptor.symbolicTraits.contains(.traitMonoSpace))
    let keyword = theme.syntaxColors[Int(NSCMarkdownSyntaxToken.keyword.rawValue)]
    XCTAssertEqual(c.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? UIColor, keyword)
    let number = theme.syntaxColors[Int(NSCMarkdownSyntaxToken.number.rawValue)]
    XCTAssertEqual(c.attribute(.foregroundColor, at: (c.string as NSString).range(of: "1").location, effectiveRange: nil) as? UIColor, number)
  }

  func testComposer() {
    let v = NSCMarkdownTextView(frame: CGRect(x: 0, y: 0, width: 320, height: 480), textContainer: nil)
    v.markdown = "- a"
    v.selectedRange = NSRange(location: 3, length: 0)
    v.insertText("\n")
    XCTAssertEqual(v.markdown, "- a\n- ")
    XCTAssertEqual(v.selectedRange.location, 6)
    v.insertText("\n")
    XCTAssertEqual(v.markdown, "- a\n")

    v.markdown = "make 🚀 bold"
    v.selectedRange = NSRange(location: 8, length: 4)
    XCTAssertTrue(v.run(.strong))
    XCTAssertEqual(v.markdown, "make 🚀 **bold**")
    XCTAssertEqual(v.selectedRange, NSRange(location: 10, length: 4))
    XCTAssertNotEqual(v.styleAt(11) & NSCMarkdownStyle.strong.rawValue, 0)
    XCTAssertNotEqual(v.styleAt(8) & NSCMarkdownComposerMark.syntax.rawValue, 0)
    let f = v.textStorage.attribute(.font, at: 11, effectiveRange: nil) as! UIFont
    XCTAssertTrue(f.fontDescriptor.symbolicTraits.contains(.traitBold))
    XCTAssertTrue(v.run(.strong))
    XCTAssertEqual(v.markdown, "make 🚀 bold")
    XCTAssertEqual(v.styleAt(9), 0)
    let plain = v.textStorage.attribute(.font, at: 9, effectiveRange: nil) as! UIFont
    XCTAssertFalse(plain.fontDescriptor.symbolicTraits.contains(.traitBold))
    v.selectedRange = NSRange(location: 0, length: 0)
    v.run(.heading, arg: 2)
    XCTAssertEqual(v.markdown, "## make 🚀 bold")

    var seed: UInt64 = 7
    func rnd(_ n: Int) -> Int {
      seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17
      return Int(seed % UInt64(max(n, 1)))
    }
    let snippets = ["x", " ", "\n", "**", "_", "`", "```\n", "> ", "- ", "# ", "[l](u)", "🚀", "é", "\n\n"]
    v.markdown = Corpus(seed: 3, bytes: 4096).text
    for _ in 0..<300 {
      let len = v.textStorage.length
      var at = rnd(len + 1)
      if at > 0, at < len, UTF16.isTrailSurrogate(v.textStorage.mutableString.character(at: at)) { at -= 1 }
      v.textStorage.replaceCharacters(in: NSRange(location: at, length: 0), with: snippets[rnd(snippets.count)])
    }
    let fresh = NSCMarkdownTextView(frame: v.frame, textContainer: nil)
    fresh.markdown = v.markdown
    XCTAssertTrue(v.textStorage.isEqual(to: fresh.textStorage), "edited attributes differ from a fresh editor")

    for kb in [1, 8] {
      let t = NSCMarkdownTextView(frame: v.frame, textContainer: nil)
      t.markdown = Corpus(seed: 3, bytes: kb << 10).text
      for (name, middle) in [("middle", true), ("end", false)] {
        var times = [UInt64]()
        let at = middle ? t.textStorage.length / 2 : t.textStorage.length
        for i in 0..<300 {
          let t0 = now()
          t.textStorage.replaceCharacters(in: NSRange(location: at + i, length: 0), with: i % 7 == 6 ? " " : "x")
          times.append(now() - t0)
        }
        times.sort()
        print(String(format: "MDBENCH composer keystroke in %d KB at the %@: p50 %.1f µs  p99 %.1f µs", kb, name, Double(times[150]) / 1e3, Double(times[297]) / 1e3))
      }
    }
  }
}
