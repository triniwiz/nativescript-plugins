@testable import MarkdownNative
import UIKit
import XCTest

private let sample = """
# Release notes

Some **bold**, *italic*, `code`, ~~gone~~ and a [link](https://example.com/a) in a paragraph \
that is long enough to wrap onto a second line on a phone.

## Lists

- first item
- second item with `code`
  - nested bullet
1. one
2. two
- [x] done task
- [ ] open task

> A quote that spans
> two lines.
>
> > Nested quote.

> [!WARNING]
> Careful here.

```swift
let x = 1
print(x)
```

| Name | Count | Note |
|:-----|------:|:----:|
| apples | 3 | [fresh](https://example.com/f) |
| pears | 12 | ripe |

---

Footnote ref[^1].

[^1]: The note.
"""

final class MarkdownViewTests: XCTestCase {
  private func makeView(width: CGFloat = 390, height: CGFloat = 844) -> (UIWindow, NSCMarkdownView) {
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: width, height: height))
    let v = NSCMarkdownView(frame: window.bounds)
    v.contentInset = UIEdgeInsets(top: 8, left: 16, bottom: 8, right: 16)
    window.addSubview(v)
    window.isHidden = false
    v.layoutIfNeeded()
    return (window, v)
  }

  private func settle(_ v: NSCMarkdownView) {
    v.flushNow()
    v.layoutIfNeeded()
    v.collection.layoutIfNeeded()
  }

  /// Every visible cell shows its block's rendered text and is placed at its item frame.
  private func checkVisible(_ v: NSCMarkdownView, file: StaticString = #filePath, line: UInt = #line) {
    let blocks = v.document.blocks
    XCTAssertEqual(v.tops.count, blocks.count + 1, file: file, line: line)
    for cell in v.collection.visibleCells {
      guard let c = cell as? BlockCell, let ip = v.collection.indexPath(for: cell) else { continue }
      let b = blocks[ip.item]
      XCTAssertTrue(c.block === b || b.content == nil, "item \(ip.item) shows another block", file: file, line: line)
      XCTAssertEqual(cell.frame.minY, v.tops[ip.item], accuracy: 0.5, file: file, line: line)
      let rendered = b.content == nil ? nil : NSCMarkdownSpans.render(b, theme: v.theme)
      if let r = rendered, let storage = (cell as? TextCell)?.storage ?? (cell as? CodeCell)?.storage {
        XCTAssertEqual(storage.string, r.string, "item \(ip.item) text differs", file: file, line: line)
        let code = cell is CodeCell
        let (fs, fm, fc) = textStack(width: code ? .greatestFiniteMagnitude : v.itemWidth - v.lead(b))
        _ = fm
        fs.setAttributedString(r)
        var h = used(fm, fc).height
        if code { h += v.codeInsets(b).top + v.codeInsets(b).bottom }
        XCTAssertEqual(b.measuredHeight, ceil(h), accuracy: 0.5, "item \(ip.item) height", file: file, line: line)
        XCTAssertEqual(cell.frame.height, v.gap(ip.item, b) + b.measuredHeight, accuracy: 0.5, "item \(ip.item) frame", file: file, line: line)
      }
    }
  }

  func testStreamingMatchesOneShot() {
    let c = Corpus(seed: 5, bytes: 96 << 10, kind: 0)
    let one = NSCMarkdownDocument(extensions: -1, flags: 0)
    one.setText(c.text as NSString, finished: true)
    one.flush()
    let expected = snapshot(one)
    let theme = NSCMarkdownTheme()
    let expectedText = one.blocks.map { NSCMarkdownSpans.render($0, theme: theme).string }

    for scrolling in [false, true] {
      let (w, v) = makeView()
      v.scrollEnabled = scrolling
      for (i, t) in c.tokens.enumerated() {
        v.append(t)
        if i % 4 == 3 {
          settle(v)
          if i % 512 == 511 { checkVisible(v) }
        }
      }
      v.finish()
      settle(v)
      checkVisible(v)
      let got = v.document.blocks
      XCTAssertEqual(got.count, expected.count)
      if scrolling {
        XCTAssertTrue(v.collection.contentOffset.y > 0, "followed the end")
        for (i, b) in got.enumerated() {
          XCTAssertEqual(b.kind, expected[i].kind)
          XCTAssertEqual(b.flags, expected[i].flags)
        }
        let start = max(0, got.count - 30)
        for i in start..<got.count {
          XCTAssertEqual(Snapshot(got[i]), expected[i], "block \(i)")
          XCTAssertEqual(NSCMarkdownSpans.render(got[i], theme: v.theme).string, expectedText[i], "block \(i)")
        }
        let maxY = v.contentHeight + v.contentInset.bottom - v.bounds.height
        XCTAssertEqual(v.collection.contentOffset.y, maxY, accuracy: 1)
      } else {
        XCTAssertEqual(snapshot(v.document), expected)
        for (i, b) in got.enumerated() {
          XCTAssertEqual(NSCMarkdownSpans.render(b, theme: v.theme).string, expectedText[i], "block \(i)")
        }
      }
      _ = w
    }
  }

  func testScrollingBackLoadsContent() {
    let c = Corpus(seed: 9, bytes: 128 << 10, kind: 0)
    let (w, v) = makeView()
    v.setMarkdown(c.text, finished: true)
    settle(v)
    let n = v.document.blocks.count
    XCTAssertGreaterThan(n, 200)
    XCTAssertNil(v.document.blocks[0].content, "only the tail is in the window")
    v.collection.contentOffset = CGPoint(x: 0, y: -v.contentInset.top)
    settle(v)
    settle(v)
    XCTAssertNotNil(v.document.blocks[0].content)
    checkVisible(v)
    let top = v.collection.indexPathsForVisibleItems.map(\.item).min() ?? -1
    XCTAssertEqual(top, 0)
    _ = w
  }

  func testEstimatedBlocksSettleWhileScrolling() {
    let c = Corpus(seed: 11, bytes: 96 << 10, kind: 0)
    let (w, v) = makeView()
    v.followEnd = false
    v.setMarkdown(c.text, finished: true)
    settle(v)
    checkVisible(v)
    let measured = v.document.blocks.filter { $0.measuredWidth > 0 }.count
    XCTAssertLessThan(measured, 60, "only the first screens are measured up front")
    var y: CGFloat = 0
    while y < v.contentHeight {
      y += 350
      v.collection.contentOffset = CGPoint(x: 0, y: y)
      settle(v)
      checkVisible(v)
    }
    while y > 0 {
      y -= 500
      v.collection.contentOffset = CGPoint(x: 0, y: max(0, y))
      settle(v)
      checkVisible(v)
    }
    _ = w
  }

  func testNonScrollingHeight() {
    let (w, v) = makeView(width: 320, height: 100)
    v.scrollEnabled = false
    v.setMarkdown(sample, finished: true)
    settle(v)
    let fit = v.sizeThatFits(CGSize(width: 320, height: CGFloat.greatestFiniteMagnitude))
    let inset = v.contentInset.top + v.contentInset.bottom
    XCTAssertEqual(fit.height, ceil(v.contentHeight + inset), accuracy: 1)
    XCTAssertEqual(v.intrinsicContentSize.height, fit.height, accuracy: 1)
    let lines = sample.split(separator: "\n", omittingEmptySubsequences: false).count
    XCTAssertGreaterThan(fit.height, CGFloat(lines) * 12)
    XCTAssertLessThan(fit.height, CGFloat(lines) * 60)
    let narrow = v.sizeThatFits(CGSize(width: 200, height: CGFloat.greatestFiniteMagnitude))
    XCTAssertGreaterThan(narrow.height, fit.height)
    report("view: sample at 320 pt is \(fit.height) pt tall, at 200 pt \(narrow.height) pt")
    _ = w
  }

  func testSpoilersAndMentions() {
    let (w, v) = makeView()
    v.configure(NSCMarkdownExtensions.default.rawValue | NSCMarkdownExtensions.spoilers.rawValue | NSCMarkdownExtensions.mentions.rawValue, 0)
    var mentioned: [String] = []
    v.onMentionTap = { mentioned.append($0) }
    v.setMarkdown("@ann ||hidden words|| and @b.o.b\n", finished: true)
    settle(v)
    let b = v.document.blocks[0]
    let p = NSCMarkdownSpans.render(b, theme: v.theme)
    let s = p.string as NSString
    XCTAssertEqual(p.string, "@ann hidden words and @b.o.b")
    XCTAssertEqual(p.attribute(.backgroundColor, at: s.range(of: "hidden").location, effectiveRange: nil) as? UIColor, v.theme.spoilerColor)
    XCTAssertEqual(spokenText(p), "@ann spoiler and @b.o.b")
    XCTAssertNil(p.attribute(.link, at: s.range(of: "hidden").location, effectiveRange: nil))

    v.open(p.attribute(tapKey, at: 0, effectiveRange: nil) as! String)
    v.open(p.attribute(tapKey, at: s.range(of: "@b.o.b").location, effectiveRange: nil) as! String)
    XCTAssertEqual(mentioned, ["ann", "b.o.b"])

    v.open(p.attribute(tapKey, at: s.range(of: "words").location, effectiveRange: nil) as! String)
    settle(v)
    let shown = NSCMarkdownSpans.render(b, theme: v.theme)
    XCTAssertNil(shown.attribute(.backgroundColor, at: s.range(of: "hidden").location, effectiveRange: nil))
    XCTAssertEqual(spokenText(shown), shown.string)
    _ = w
  }

  func testMathDrawsAsAttachments() {
    let (w, v) = makeView()
    v.setMarkdown("Euler: $e^{i\\pi} + 1 = 0$ and $\\frac{bad$.\n\n$$\\int_0^1 x\\,dx = \\frac{1}{2}$$\n", finished: true)
    settle(v)
    let p = NSCMarkdownSpans.render(v.document.blocks[0], theme: v.theme)
    var maths: [MathAttachment] = []
    p.enumerateAttribute(.attachment, in: NSRange(location: 0, length: p.length)) { a, _, _ in
      if let m = a as? MathAttachment { maths.append(m) }
    }
    XCTAssertEqual(maths.map(\.tex), ["e^{i\\pi} + 1 = 0"])
    XCTAssertTrue(p.string.contains("\\frac{bad"))
    XCTAssertEqual(spokenText(p), "Euler: e^{i\\pi} + 1 = 0 and $\\frac{bad$.")
    let image = maths[0].image(forBounds: CGRect(x: 0, y: 0, width: 60, height: 20), textContainer: nil, characterIndex: 0)
    XCTAssertNotNil(image)

    let d = NSCMarkdownSpans.render(v.document.blocks[1], theme: v.theme)
    XCTAssertEqual(d.length, 1)
    let m = d.attribute(.attachment, at: 0, effectiveRange: nil) as? MathAttachment
    XCTAssertNotNil(m)
    XCTAssertGreaterThan(m!.math.height + m!.math.depth, 1)
    _ = w
  }

  func testLinkTap() {
    let (w, v) = makeView()
    var tapped: [String] = []
    v.onLinkTap = { tapped.append($0); return true }
    v.setMarkdown("[first](https://example.com/one) and more text\n\n| a |\n|---|\n| [cell](https://example.com/two) |", finished: true)
    settle(v)
    let p = CGPoint(x: v.contentInset.left + 6, y: v.contentInset.top + 6)
    XCTAssertEqual(v.link(at: p), "https://example.com/one")
    XCTAssertTrue(v.tapLink(at: p))
    XCTAssertEqual(tapped, ["https://example.com/one"])
    XCTAssertNil(v.link(at: CGPoint(x: v.bounds.width - 30, y: v.contentInset.top + 6)))
    let table = v.collection.visibleCells.compactMap { $0 as? TableCell }.first
    XCTAssertNotNil(table)
    if let t = table, let layout = t.grid.table {
      let r = layout.rect(1, 0)
      let p2 = t.grid.convert(CGPoint(x: r.midX, y: r.midY), to: v)
      XCTAssertEqual(v.link(at: p2), "https://example.com/two")
    }
    _ = w
  }

  func testSampleRendersEveryKind() {
    let (w, v) = makeView()
    v.setMarkdown(sample, finished: true)
    settle(v)
    checkVisible(v)
    let cells = v.collection.visibleCells
    XCTAssertTrue(cells.contains { $0 is CodeCell })
    XCTAssertTrue(cells.contains { $0 is TableCell })
    XCTAssertTrue(cells.contains { $0 is RuleCell })
    let texts = cells.compactMap { $0 as? TextCell }
    XCTAssertTrue(texts.contains { $0.surface.accessibilityTraits.contains(.header) })
    XCTAssertTrue(texts.contains { $0.surface.accessibilityLabel?.hasPrefix("checked") == true })
    XCTAssertTrue(texts.contains { $0.surface.accessibilityLabel?.hasPrefix("1.") == true })
    XCTAssertTrue(texts.contains { $0.surface.accessibilityLabel?.hasPrefix("bullet") == true })
    let code = cells.compactMap { $0 as? CodeCell }.first
    XCTAssertEqual(code?.text.accessibilityLabel, "Code block, swift")
    if let b = code?.block {
      XCTAssertEqual(v.codeText(b), "let x = 1\nprint(x)")
    }

    v.theme.font = .systemFont(ofSize: 20)
    settle(v)
    checkVisible(v)

    for (name, style) in [("light", UIUserInterfaceStyle.light), ("dark", .dark)] {
      w.overrideUserInterfaceStyle = style
      w.backgroundColor = .systemBackground
      v.theme.font = .systemFont(ofSize: 17)
      settle(v)
      w.layoutIfNeeded()
      func display(_ l: CALayer) {
        l.displayIfNeeded()
        l.sublayers?.forEach(display)
      }
      display(w.layer)
      let image = UIGraphicsImageRenderer(bounds: w.bounds).image { ctx in
        UIColor.systemBackground.resolvedColor(with: w.traitCollection).setFill()
        ctx.fill(w.bounds)
        w.layer.render(in: ctx.cgContext)
      }
      if let data = image.pngData() {
        try? data.write(to: URL(fileURLWithPath: "/tmp/mdn-view-\(name).png"))
      }
    }
  }

  func testCodeCopySpansChunks() {
    let lines = (0..<300).map { "line \($0)" }
    let (w, v) = makeView()
    v.setMarkdown("intro\n\n```\n" + lines.joined(separator: "\n") + "\n```\n", finished: true)
    settle(v)
    let chunks = v.document.blocks.filter { $0.kind == 3 }
    XCTAssertGreaterThan(chunks.count, 1)
    XCTAssertEqual(v.codeText(chunks[1]), lines.joined(separator: "\n"))
    _ = w
  }

  func testStreamingFrameCost() {
    let c = Corpus(seed: 3, bytes: 512 << 10, kind: 0)
    let (w, v) = makeView()
    var times = [UInt64]()
    times.reserveCapacity(c.tokens.count / 4)
    for (i, t) in c.tokens.enumerated() {
      v.append(t)
      if i % 4 == 3 {
        let t0 = now()
        settle(v)
        times.append(now() - t0)
      }
    }
    v.finish()
    settle(v)
    report(String(format: "view: stream 512 KB chat, %d frames, flush+layout p50 %.1f µs p99 %.1f µs max %.1f µs", times.count, percentile(times, 0.5), percentile(times, 0.99), percentile(times, 1)))

    let big = Corpus(seed: 4, bytes: 8 << 20, kind: 0)
    let (w2, v2) = makeView()
    let t0 = now()
    v2.setMarkdown(big.text, finished: true)
    settle(v2)
    let load = Double(now() - t0) / 1e6
    var scroll = [UInt64]()
    var y = v2.collection.contentOffset.y
    for _ in 0..<200 {
      y = max(0, y - 400)
      let t1 = now()
      v2.collection.contentOffset.y = y
      settle(v2)
      scroll.append(now() - t1)
    }
    report(String(format: "view: setMarkdown 8 MB (%d blocks) to first frame %.1f ms; scroll 400 pt steps p50 %.1f µs p99 %.1f µs", v2.document.blocks.count, load, percentile(scroll, 0.5), percentile(scroll, 0.99)))
    checkVisible(v2)
    _ = (w, w2)
  }
}
