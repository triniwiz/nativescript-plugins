import UIKit

@objcMembers
public final class NSCMarkdownComposerEdit: NSObject {
  public let range: NSRange
  public let text: String
  public let selection: NSRange

  init(range: NSRange, text: String, selection: NSRange) {
    self.range = range
    self.text = text
    self.selection = selection
  }
}

/// Highlighting and editing commands for markdown source, independent of any view.
public final class NSCMarkdownComposer {
  private let handle = mdn_composer_create()!
  private var scratch = [UInt16]()

  public init() {}

  deinit {
    mdn_composer_destroy(handle)
  }

  /// Replaces the whole text.
  public func set(_ text: NSString) -> MdnComposerSpans {
    withUnits(text, NSRange(location: 0, length: text.length)) { mdn_composer_set_utf16(handle, $0, $1) }
  }

  /// Replaces `start..<oldEnd` with `text[inserted]`; resends the whole text if the composer fell out of step.
  public func edit(start: Int, oldEnd: Int, text: NSString, inserted: NSRange) -> MdnComposerSpans {
    let r = withUnits(text, inserted) { mdn_composer_edit_utf16(handle, start, oldEnd, $0, $1, text.length) }
    return r.ok ? r : set(text)
  }

  public func command(_ command: NSCMarkdownCommand, selection: NSRange, arg: Int = 0, url: String = "") -> NSCMarkdownComposerEdit? {
    var out = MdnComposerEdit()
    let units = Array(url.utf16)
    let applied = units.withUnsafeBufferPointer {
      mdn_composer_command(handle, selection.location, selection.location + selection.length, UInt32(command.rawValue), UInt32(max(arg, 0)), $0.baseAddress, $0.count, &out)
    }
    guard applied else { return nil }
    let text = out.text_len == 0 ? "" : String(utf16CodeUnits: out.text, count: out.text_len)
    return NSCMarkdownComposerEdit(
      range: NSRange(location: out.start, length: out.end - out.start),
      text: text,
      selection: NSRange(location: out.sel_start, length: out.sel_end - out.sel_start))
  }

  private func withUnits(_ s: NSString, _ range: NSRange, _ body: (UnsafePointer<UInt16>?, Int) -> MdnComposerSpans) -> MdnComposerSpans {
    let n = range.length
    if n == 0 { return body(nil, 0) }
    if range.location == 0, let p = CFStringGetCharactersPtr(s as CFString) {
      return body(p, n)
    }
    if scratch.count < n { scratch = [UInt16](repeating: 0, count: max(n, scratch.count * 2)) }
    return scratch.withUnsafeMutableBufferPointer {
      s.getCharacters($0.baseAddress!, range: range)
      return body($0.baseAddress, n)
    }
  }
}

@objcMembers
public final class NSCMarkdownComposerTheme: NSObject {
  public var font: UIFont = .preferredFont(forTextStyle: .body) { didSet { cache.removeAll() } }
  public var textColor: UIColor = .label { didSet { cache.removeAll() } }
  public var syntaxColor: UIColor = .tertiaryLabel { didSet { cache.removeAll() } }
  public var linkColor: UIColor = .link { didSet { cache.removeAll() } }
  public var quoteColor: UIColor = .secondaryLabel { didSet { cache.removeAll() } }
  public var htmlColor: UIColor = .systemPink { didSet { cache.removeAll() } }
  public var checkedColor: UIColor = .systemGreen { didSet { cache.removeAll() } }
  public var codeBackground: UIColor = UIColor(white: 0.5, alpha: 0.11) { didSet { cache.removeAll() } }
  public var headingScale: [CGFloat] = [1.5, 1.3, 1.15, 1.05, 1, 0.95] { didSet { cache.removeAll() } }

  private var cache = [Int64: [NSAttributedString.Key: Any]]()

  public var base: [NSAttributedString.Key: Any] { attributes(style: 0, payload: 0) }

  /// Attributes for a highlight span, cached by style and heading level.
  public func attributes(style: Int32, payload: Int32) -> [NSAttributedString.Key: Any] {
    let s = Int(style)
    let level = s & Int(NSCMarkdownComposerMark.heading.rawValue) != 0 ? Int(payload & 0xF) : 0
    let key = Int64(style) << 8 | Int64(level)
    if let a = cache[key] { return a }
    let mono = s & (Int(NSCMarkdownStyle.code.rawValue) | Int(NSCMarkdownComposerMark.codeBlock.rawValue) | Int(NSCMarkdownStyle.math.rawValue) | Int(NSCMarkdownStyle.mathDisplay.rawValue)) != 0
    var size = font.pointSize
    if level > 0 { size *= headingScale[min(max(level, 1), headingScale.count) - 1] }
    if s & (Int(NSCMarkdownStyle.superscript.rawValue) | Int(NSCMarkdownStyle.subscript.rawValue)) != 0 { size *= 0.85 }
    var f: UIFont = mono ? .monospacedSystemFont(ofSize: size, weight: .regular) : font.withSize(size)
    var traits: UIFontDescriptor.SymbolicTraits = []
    if s & (Int(NSCMarkdownStyle.strong.rawValue) | Int(NSCMarkdownComposerMark.heading.rawValue)) != 0 { traits.insert(.traitBold) }
    if s & Int(NSCMarkdownStyle.emphasis.rawValue) != 0 { traits.insert(.traitItalic) }
    if !traits.isEmpty, let d = f.fontDescriptor.withSymbolicTraits(f.fontDescriptor.symbolicTraits.union(traits)) {
      f = UIFont(descriptor: d, size: size)
    }
    var a: [NSAttributedString.Key: Any] = [.font: f]
    let color: UIColor
    if s & Int(NSCMarkdownComposerMark.checked.rawValue) != 0 {
      color = checkedColor
    } else if s & (Int(NSCMarkdownComposerMark.syntax.rawValue) | Int(NSCMarkdownComposerMark.metadata.rawValue)) != 0 {
      color = syntaxColor
    } else if s & Int(NSCMarkdownStyle.link.rawValue | NSCMarkdownStyle.footnoteRef.rawValue) != 0 {
      color = linkColor
    } else if s & Int(NSCMarkdownStyle.html.rawValue) != 0 {
      color = htmlColor
    } else if s & Int(NSCMarkdownComposerMark.quote.rawValue) != 0 {
      color = quoteColor
    } else {
      color = textColor
    }
    a[.foregroundColor] = color
    if mono { a[.backgroundColor] = codeBackground }
    if s & Int(NSCMarkdownStyle.strike.rawValue) != 0 && s & Int(NSCMarkdownComposerMark.syntax.rawValue) == 0 {
      a[.strikethroughStyle] = NSUnderlineStyle.single.rawValue
    }
    cache[key] = a
    return a
  }
}

/// A markdown source editor: syntax is styled as it is typed, lists and quotes continue on
/// return, and `run` applies toolbar commands.
@objcMembers
open class NSCMarkdownTextView: UITextView, NSTextStorageDelegate {
  public let composer = NSCMarkdownComposer()

  public var theme = NSCMarkdownComposerTheme() {
    didSet { restyleAll() }
  }

  /// Called with the style bits at the caret when the selection or text changes.
  public var onStyleChanged: ((Int32) -> Void)?

  /// Spans as start, end, style, payload, mirrored so `styleAt` can answer without a round trip.
  private var spans = [Int32]()
  private var lastLength = 0
  private var lastStyle: Int32 = -1

  public override init(frame: CGRect, textContainer: NSTextContainer?) {
    super.init(frame: frame, textContainer: textContainer)
    setUp()
  }

  public required init?(coder: NSCoder) {
    super.init(coder: coder)
    setUp()
  }

  private func setUp() {
    textStorage.delegate = self
    typingAttributes = theme.base
    autocorrectionType = .no
    smartQuotesType = .no
    smartDashesType = .no
    if textStorage.length > 0 { restyleAll() }
  }

  /// The markdown source.
  public var markdown: String {
    get { textStorage.string }
    set { text = newValue }
  }

  /// Applies a command at the selection; returns false when it did not apply.
  @discardableResult
  public func run(_ command: NSCMarkdownCommand, arg: Int = 0, url: String = "") -> Bool {
    guard let ed = composer.command(command, selection: selectedRange, arg: arg, url: url),
          let from = position(from: beginningOfDocument, offset: ed.range.location),
          let to = position(from: from, offset: ed.range.length),
          let range = textRange(from: from, to: to)
    else { return false }
    replace(range, withText: ed.text)
    selectedRange = ed.selection
    notifyStyle()
    return true
  }

  open override func insertText(_ text: String) {
    super.insertText(text)
    if text == "\n" { run(.newline) }
  }

  /// Style bits of the text at `offset`.
  public func styleAt(_ offset: Int) -> Int32 {
    var lo = 0
    var hi = spans.count / 4 - 1
    while lo <= hi {
      let mid = (lo + hi) / 2
      let s = Int(spans[mid * 4])
      let e = Int(spans[mid * 4 + 1])
      if offset < s { hi = mid - 1 } else if offset >= e { lo = mid + 1 } else { return spans[mid * 4 + 2] }
    }
    return 0
  }

  open override var selectedTextRange: UITextRange? {
    didSet { notifyStyle() }
  }

  private func notifyStyle() {
    guard let cb = onStyleChanged else { return }
    let at = selectedRange.location
    let style = styleAt(at > 0 ? at - 1 : 0)
    if style != lastStyle {
      lastStyle = style
      cb(style)
    }
  }

  private func restyleAll() {
    let s = textStorage
    s.beginEditing()
    s.setAttributes(theme.base, range: NSRange(location: 0, length: s.length))
    s.endEditing()
    spans.removeAll()
    lastLength = 0
    apply(composer.set(s.mutableString), to: s)
    typingAttributes = theme.base
  }

  public func textStorage(_ textStorage: NSTextStorage, didProcessEditing editedMask: NSTextStorage.EditActions, range editedRange: NSRange, changeInLength delta: Int) {
    guard editedMask.contains(.editedCharacters) else { return }
    let newEnd = editedRange.location + editedRange.length
    let r = composer.edit(start: editedRange.location, oldEnd: newEnd - delta, text: textStorage.mutableString, inserted: editedRange)
    apply(r, to: textStorage)
    typingAttributes = theme.base
    notifyStyle()
  }

  private func apply(_ r: MdnComposerSpans, to s: NSTextStorage) {
    let len = s.length
    let lo = min(r.dirty_start, len)
    let hi = min(max(r.dirty_end, lo), len)
    if hi > lo { s.setAttributes(theme.base, range: NSRange(location: lo, length: hi - lo)) }
    let mid = UnsafeBufferPointer(start: r.data, count: r.len)
    for i in stride(from: 0, to: mid.count, by: 4) {
      let a = min(Int(mid[i]), len)
      let b = min(max(Int(mid[i + 1]), a), len)
      if b > a { s.setAttributes(theme.attributes(style: mid[i + 2], payload: mid[i + 3]), range: NSRange(location: a, length: b - a)) }
    }
    let oldEnd = max(spans.count / 4 - r.suffix, r.prefix)
    let delta = Int32(len - lastLength)
    var next = [Int32]()
    next.reserveCapacity(r.count * 4)
    next.append(contentsOf: spans[0..<(r.prefix * 4)])
    next.append(contentsOf: mid)
    for i in stride(from: oldEnd * 4, to: spans.count, by: 4) {
      next.append(spans[i] + delta)
      next.append(spans[i + 1] + delta)
      next.append(spans[i + 2])
      next.append(spans[i + 3])
    }
    spans = next
    lastLength = len
  }
}
