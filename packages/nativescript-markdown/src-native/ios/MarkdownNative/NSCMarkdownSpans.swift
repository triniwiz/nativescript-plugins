import UIKit

private let styleStrong = NSCMarkdownStyle.strong.rawValue
private let styleEmphasis = NSCMarkdownStyle.emphasis.rawValue
private let styleStrike = NSCMarkdownStyle.strike.rawValue
private let styleCode = NSCMarkdownStyle.code.rawValue
private let styleLink = NSCMarkdownStyle.link.rawValue
private let styleSuperscript = NSCMarkdownStyle.superscript.rawValue
private let styleSubscript = NSCMarkdownStyle.`subscript`.rawValue
private let styleMath = NSCMarkdownStyle.math.rawValue
private let styleFootnoteRef = NSCMarkdownStyle.footnoteRef.rawValue
private let styleUnderline = NSCMarkdownStyle.underline.rawValue
private let styleMark = NSCMarkdownStyle.mark.rawValue
private let styleToken = NSCMarkdownStyle.token.rawValue
private let styleSpoiler = NSCMarkdownStyle.spoiler.rawValue
private let styleMention = NSCMarkdownStyle.mention.rawValue

/// Tap targets (urls, mentions, spoilers). TextKit 1 restyles `.link` ranges with its own tint and underline,
/// so the canvas keeps them under this key; the selectable text view mirrors it to `.link`.
let tapKey = NSAttributedString.Key("NSCMarkdownTap")

/// `tapKey` values for taps the view handles itself.
let mentionScheme = "nsc-mention:"
let spoilerScheme = "nsc-spoiler:"

private let kindParagraph = NSCMarkdownKind.paragraph.rawValue
private let kindHeading = NSCMarkdownKind.heading.rawValue
private let kindCode = NSCMarkdownKind.code.rawValue
private let kindHtml = NSCMarkdownKind.html.rawValue
private let kindMath = NSCMarkdownKind.math.rawValue
private let styleMathDisplay = NSCMarkdownStyle.mathDisplay.rawValue
private let anyMath = styleMath | styleMathDisplay

private let emptyString = NSAttributedString()
private let single = NSNumber(value: NSUnderlineStyle.single.rawValue)

/// Smaller blocks are rebuilt; larger ones keep a mutable string that appends patch in place.
private let patchMin = 1024

@objcMembers
public final class NSCMarkdownSpans: NSObject {
  /// Brings `block.rendered` up to date, patching it in place after an append when it can.
  /// Run ranges are UTF-16, so documents created with `flagUtf8` cannot be rendered.
  public static func render(_ block: NSCMarkdownBlock, theme: NSCMarkdownTheme) -> NSAttributedString {
    guard let c = block.content else { return emptyString }
    if block.staleText == Int.max, let r = block.rendered { return r }
    let math = hasMath(c)
    if math { block.patchFrom = -1 }
    guard !math, block.staleText > 0, block.staleText != Int.max, let s = block.rendered as? NSMutableAttributedString else {
      let r = build(block, theme: theme)
      block.rendered = r
      return r
    }
    let keep = block.staleText
    let from = min(keep, block.staleFrom)
    let style = blockStyle(block)
    s.beginEditing()
    s.replaceCharacters(in: NSRange(location: keep, length: s.length - keep), with: c.text.substring(from: keep))
    s.setAttributes(theme.base(style.baseIndex), range: NSRange(location: from, length: s.length - from))
    addRuns(s, block, c, from: block.staleRuns, style: style, theme: theme)
    s.endEditing()
    block.staleText = Int.max
    block.staleRuns = Int.max
    block.staleFrom = Int.max
    return s
  }

  public static func build(_ block: NSCMarkdownBlock, theme: NSCMarkdownTheme) -> NSAttributedString {
    guard let c = block.content else { return emptyString }
    block.staleText = Int.max
    block.staleRuns = Int.max
    block.staleFrom = Int.max
    let text = c.text as String
    let style = blockStyle(block)
    if c.runs.isEmpty && block.kind == kindParagraph && c.text.length < patchMin {
      return NSAttributedString(string: text, attributes: theme.base(0))
    }
    let s = NSMutableAttributedString(string: text, attributes: theme.base(style.baseIndex))
    if c.runs.isEmpty { return s }
    s.beginEditing()
    addRuns(s, block, c, from: 0, style: style, theme: theme)
    if hasMath(c) { drawMath(s, block, c, style: style, theme: theme) }
    s.endEditing()
    return s
  }

  private static func hasMath(_ c: NSCMarkdownContent) -> Bool {
    let runs = c.runs
    var i = 2
    while i < runs.count {
      if runs[i] & anyMath != 0 { return true }
      i += 4
    }
    return false
  }

  /// Swaps each math span for an attachment that draws it; TeX that doesn't parse stays as text.
  private static func drawMath(_ s: NSMutableAttributedString, _ block: NSCMarkdownBlock, _ c: NSCMarkdownContent, style: BlockStyle, theme: NSCMarkdownTheme) {
    let runs = c.runs
    var spans: [(NSRange, Bool)] = []
    var i = 0
    while i < runs.count {
      if runs[i + 2] & anyMath != 0 {
        let start = Int(runs[i])
        let display = runs[i + 2] & styleMathDisplay != 0 || block.kind == kindMath
        while i + 4 < runs.count && runs[i + 6] & anyMath != 0 && runs[i + 4] == runs[i + 1] { i += 4 }
        spans.append((NSRange(location: start, length: Int(runs[i + 1]) - start), display))
      }
      i += 4
    }
    let size = theme.font(level: style.level, traits: style.traits).pointSize
    var centered = false
    for (r, display) in spans.reversed() {
      let tex = c.text.substring(with: r)
      guard let m = MathLayout.make(tex, display: display) else { continue }
      var attrs = s.attributes(at: r.location, effectiveRange: nil)
      attrs[.attachment] = MathAttachment(m, tex: tex, size: display ? size * 1.21 : size, color: theme.textColor)
      s.replaceCharacters(in: r, with: NSAttributedString(string: "\u{FFFC}", attributes: attrs))
      centered = centered || (display && r.length == c.text.length)
    }
    if centered {
      let p = NSMutableParagraphStyle()
      p.alignment = .center
      s.addAttribute(.paragraphStyle, value: p, range: NSRange(location: 0, length: s.length))
    }
  }

  private struct BlockStyle {
    let level: Int
    let traits: Int
    let baseIndex: Int
  }

  private static func blockStyle(_ block: NSCMarkdownBlock) -> BlockStyle {
    switch block.kind {
    case kindHeading:
      let level = min(max(Int(block.level), 1), 6)
      return BlockStyle(level: level, traits: NSCMarkdownTheme.bold, baseIndex: level)
    case kindCode, kindHtml:
      return BlockStyle(level: 0, traits: NSCMarkdownTheme.mono, baseIndex: 7)
    default:
      return BlockStyle(level: 0, traits: 0, baseIndex: 0)
    }
  }

  private static func addRuns(_ s: NSMutableAttributedString, _ block: NSCMarkdownBlock, _ c: NSCMarkdownContent, from: Int, style: BlockStyle, theme: NSCMarkdownTheme) {
    let runs = c.runs
    let level = style.level
    let blockTraits = style.traits
    let size = theme.font(level: level, traits: blockTraits).pointSize
    var i = from * 4
    while i < runs.count {
      let start = Int(runs[i])
      let end = Int(runs[i + 1])
      let style = runs[i + 2]
      let payload = Int(runs[i + 3])
      i += 4
      if end <= start { continue }
      let r = NSRange(location: start, length: end - start)
      var traits = blockTraits
      if style & styleStrong != 0 { traits |= NSCMarkdownTheme.bold }
      if style & (styleEmphasis | styleMath) != 0 { traits |= NSCMarkdownTheme.italic }
      if style & styleCode != 0 { traits |= NSCMarkdownTheme.mono }
      let script = style & (styleSuperscript | styleFootnoteRef | styleSubscript)
      if script != 0 { traits |= NSCMarkdownTheme.small }
      if traits != blockTraits {
        s.addAttribute(.font, value: theme.font(level: level, traits: traits), range: r)
      }
      if style & styleStrike != 0 { s.addAttribute(.strikethroughStyle, value: single, range: r) }
      if style & styleUnderline != 0 { s.addAttribute(.underlineStyle, value: single, range: r) }
      if style & styleCode != 0 { s.addAttribute(.backgroundColor, value: theme.codeBackground, range: r) }
      if style & styleMark != 0 { s.addAttribute(.backgroundColor, value: theme.markBackground, range: r) }
      if style & styleToken != 0 && payload > 0 && payload < theme.syntaxColors.count {
        s.addAttribute(.foregroundColor, value: theme.syntaxColors[payload], range: r)
      }
      if style & styleLink != 0 && payload < c.urls.count {
        s.addAttributes([tapKey: c.urls[payload], .foregroundColor: theme.linkColor, .underlineStyle: single], range: r)
      }
      if style & styleMention != 0 && payload < c.urls.count {
        let handle = c.urls[payload].addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? ""
        s.addAttributes([tapKey: mentionScheme + handle, .foregroundColor: theme.mentionColor ?? theme.linkColor], range: r)
      }
      if style & styleSpoiler != 0 {
        var first = i / 4 - 1
        while first > 0 && runs[(first - 1) * 4 + 2] & styleSpoiler != 0 && runs[(first - 1) * 4 + 1] == runs[first * 4] { first -= 1 }
        let at = Int(runs[first * 4])
        if !block.revealed.contains(at) {
          s.addAttributes([.foregroundColor: theme.spoilerColor, .backgroundColor: theme.spoilerColor, tapKey: "\(spoilerScheme)\(block.id):\(at)"], range: r)
        }
      }
      if script != 0 {
        let offset = script & styleSubscript != 0 ? -size * 0.2 : size * 0.35
        s.addAttribute(.baselineOffset, value: offset, range: r)
      }
    }
  }
}
