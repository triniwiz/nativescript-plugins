import UIKit

@objcMembers
public final class NSCMarkdownTheme: NSObject {
  public var font: UIFont = .systemFont(ofSize: 17) { didSet { reset() } }
  /// Defaults to the monospaced system font at the size of `font`.
  public var monospaceFont: UIFont? { didSet { reset() } }
  public var textColor: UIColor = .label { didSet { reset() } }
  public var linkColor: UIColor = .link { didSet { reset() } }
  /// Defaults to `textColor`.
  public var codeTextColor: UIColor? { didSet { reset() } }
  public var codeBackground: UIColor = UIColor(white: 127.0 / 255.0, alpha: 28.0 / 255.0) { didSet { reset() } }
  public var markBackground: UIColor = UIColor(red: 1, green: 214.0 / 255.0, blue: 0, alpha: 90.0 / 255.0) { didSet { reset() } }
  public var quoteBarColor: UIColor = .separator { didSet { reset() } }
  public var ruleColor: UIColor = .separator { didSet { reset() } }
  public var tableBorderColor: UIColor = .separator { didSet { reset() } }
  public var headingScale: [CGFloat] = [1.75, 1.5, 1.25, 1.1, 1, 0.9] { didSet { reset() } }
  public var scriptScale: CGFloat = 0.75 { didSet { reset() } }
  /// Space above each block.
  public var blockSpacing: CGFloat = 12 { didSet { reset() } }
  /// Indent per list or quote level.
  public var indent: CGFloat = 24 { didSet { reset() } }
  /// Fill over hidden spoiler text.
  public var spoilerColor = UIColor(red: 140.0 / 255.0, green: 149.0 / 255.0, blue: 159.0 / 255.0, alpha: 1) { didSet { reset() } }
  /// Defaults to `linkColor`.
  public var mentionColor: UIColor? { didSet { reset() } }
  /// Code token colors indexed by `NSCMarkdownSyntaxToken`; index 0 is unused.
  public var syntaxColors: [UIColor] = NSCMarkdownTheme.defaultSyntaxColors { didSet { reset() } }

  public static let defaultSyntaxColors: [UIColor] = zip(NSCMarkdownSchema.syntaxLight, NSCMarkdownSchema.syntaxDark).map { light, dark in
    let l = rgb(light), d = rgb(dark)
    return UIColor { $0.userInterfaceStyle == .dark ? d : l }
  }

  private static func rgb(_ v: UInt32) -> UIColor {
    UIColor(red: CGFloat((v >> 16) & 0xFF) / 255, green: CGFloat((v >> 8) & 0xFF) / 255, blue: CGFloat(v & 0xFF) / 255, alpha: 1)
  }

  static let bold = 1
  static let italic = 2
  static let mono = 4
  static let small = 8

  private var fonts = [UIFont?](repeating: nil, count: 7 * 16)
  private var bases = [[NSAttributedString.Key: Any]?](repeating: nil, count: 8)
  /// Bumped on every change so views can drop what they rendered with the old values.
  public private(set) var version = 0
  let observers = NSHashTable<AnyObject>.weakObjects()

  private func reset() {
    for i in fonts.indices { fonts[i] = nil }
    for i in bases.indices { bases[i] = nil }
    version += 1
    for o in observers.allObjects {
      (o as? NSCMarkdownThemeObserver)?.themeChanged()
    }
  }

  /// `level` 0 is body text, 1...6 are headings.
  func font(level: Int, traits: Int) -> UIFont {
    let key = level * 16 + traits
    if let f = fonts[key] { return f }
    var size = font.pointSize
    if level > 0 { size *= headingScale[min(level, headingScale.count) - 1] }
    if traits & NSCMarkdownTheme.small != 0 { size *= scriptScale }
    var f: UIFont
    if traits & NSCMarkdownTheme.mono != 0 {
      f = monospaceFont.map { $0.withSize(size) } ?? .monospacedSystemFont(ofSize: size, weight: .regular)
    } else {
      f = font.withSize(size)
    }
    var symbolic: UIFontDescriptor.SymbolicTraits = []
    if traits & NSCMarkdownTheme.bold != 0 { symbolic.insert(.traitBold) }
    if traits & NSCMarkdownTheme.italic != 0 { symbolic.insert(.traitItalic) }
    if !symbolic.isEmpty, let d = f.fontDescriptor.withSymbolicTraits(f.fontDescriptor.symbolicTraits.union(symbolic)) {
      f = UIFont(descriptor: d, size: size)
    }
    fonts[key] = f
    return f
  }

  /// Attributes for a whole block: 0 body, 1...6 headings, 7 monospace.
  func base(_ index: Int) -> [NSAttributedString.Key: Any] {
    if let b = bases[index] { return b }
    let f: UIFont
    switch index {
    case 0: f = font(level: 0, traits: 0)
    case 7: f = font(level: 0, traits: NSCMarkdownTheme.mono)
    default: f = font(level: index, traits: NSCMarkdownTheme.bold)
    }
    let color = index == 7 ? (codeTextColor ?? textColor) : textColor
    let b: [NSAttributedString.Key: Any] = [.font: f, .foregroundColor: color]
    bases[index] = b
    return b
  }
}

protocol NSCMarkdownThemeObserver: AnyObject {
  func themeChanged()
}
