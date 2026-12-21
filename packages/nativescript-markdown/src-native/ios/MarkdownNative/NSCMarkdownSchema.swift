// Generated from src-native/schema/markdown.schema by generate.mjs; do not edit.

import Foundation

public enum NSCMarkdownLayout {
  /// Starts every op.
  public enum Op {
    public static let size = 4
    public static let code = 0
  }

  /// A block header, in INSERT (count of them) and UPDATE (one).
  public enum Header {
    public static let size = 16
    public static let id = 0
    public static let kind = 4
    public static let level = 5
    public static let flags = 6
    /// source bytes
    public static let length = 8
    public static let lines = 12
  }

  /// INSERT and REMOVE.
  public enum Span {
    public static let size = 8
    public static let at = 0
    public static let count = 4
  }

  /// CONTENT, then COUNT container records, text, runs, links, lang and the table.
  public enum Content {
    public static let size = 12
    public static let at = 0
    public static let id = 4
    public static let count = 8
  }

  public enum Container {
    public static let size = 8
    public static let kind = 0
    public static let flags = 1
    public static let depth = 2
    public static let number = 4
  }

  /// Offsets in the stream's text units.
  public enum Run {
    public static let size = 16
    public static let start = 0
    public static let end = 4
    public static let style = 8
    public static let payload = 12
  }

  /// Then COLUMNS align bytes, padded, a cell count and the cells.
  public enum Table {
    public static let size = 12
    public static let columns = 0
    public static let headRows = 4
    public static let rows = 8
  }

  public enum Cell {
    public static let size = 16
    public static let row = 0
    public static let col = 4
    public static let start = 8
    public static let end = 12
  }

  /// APPEND: keeps the first KEEP_UNITS of text, KEEP_RUNS runs and KEEP_LINKS links, then the text
  /// suffix, the new runs and the new links follow.
  public enum Append {
    public static let size = 20
    public static let at = 0
    public static let id = 4
    public static let keepUnits = 8
    public static let keepRuns = 12
    public static let keepLinks = 16
  }

  /// The Android view's theme buffer: write the fields, mark them in SET, then sync once.
  public enum Theme {
    public static let size = 40
    /// bit i marks the i-th field after SET as given
    public static let set = 0
    /// sp
    public static let textSize = 4
    public static let textColor = 8
    public static let linkColor = 12
    public static let codeTextColor = 16
    public static let codeBackground = 20
    public static let quoteBarColor = 24
    /// pixels
    public static let blockSpacing = 28
    public static let mentionColor = 32
    public static let spoilerColor = 36
  }

  /// Laid out TeX, in em with y down from the top: ITEMS math_item records follow, each with its
  /// verbs padded to 4 bytes, then its points as f32 x, y pairs.
  public enum Math {
    public static let size = 16
    public static let width = 0
    /// baseline to top
    public static let height = 4
    /// baseline to bottom
    public static let depth = 8
    public static let items = 12
  }

  public enum MathItem {
    public static let size = 20
    /// math_paint
    public static let kind = 0
    /// ARGB; 0 draws in the text color
    public static let color = 4
    /// line width for STROKE, in em
    public static let stroke = 8
    public static let verbs = 12
    public static let points = 16
  }
}

@objc(NSCMarkdownOp)
public enum NSCMarkdownOp: Int32 {
  case reset = 1
  case insert = 2
  case remove = 3
  case update = 4
  case content = 5
  /// content that keeps a prefix of what was last sent for the block
  case append = 6
}

@objc(NSCMarkdownKind)
public enum NSCMarkdownKind: Int32 {
  case paragraph = 1
  case heading = 2
  case code = 3
  case rule = 4
  case table = 5
  case html = 6
  case math = 7
}

@objc(NSCMarkdownBlockFlags)
public enum NSCMarkdownBlockFlags: Int32 {
  case open = 1
  case tight = 2
  /// code blocks and tables split into several blocks
  case firstChunk = 4
  case lastChunk = 8
  case fenced = 16
}

@objc(NSCMarkdownContainerKind)
public enum NSCMarkdownContainerKind: Int32 {
  case quote = 1
  case listItem = 2
  case footnote = 3
}

@objc(NSCMarkdownContainerFlags)
public enum NSCMarkdownContainerFlags: Int32 {
  case ordered = 1
  case first = 2
  case task = 4
  case checked = 8
}

/// In container flags from bit ALERT_SHIFT.
@objc(NSCMarkdownAlert)
public enum NSCMarkdownAlert: Int32 {
  case note = 1
  case tip = 2
  case important = 3
  case warning = 4
  case caution = 5
}

@objc(NSCMarkdownAlign)
public enum NSCMarkdownAlign: Int32 {
  case `none` = 0
  case left = 1
  case center = 2
  case right = 3
}

@objc(NSCMarkdownStyle)
public enum NSCMarkdownStyle: Int32 {
  case strong = 1
  case emphasis = 2
  case strike = 4
  case code = 8
  case link = 16
  case image = 32
  case superscript = 64
  case `subscript` = 128
  case math = 0x100
  case mathDisplay = 0x200
  case footnoteRef = 0x400
  case underline = 0x800
  case mark = 0x1000
  case html = 0x2000
  /// code syntax; payload is a token kind
  case token = 0x4000
  /// payload numbers the spoilers in the block
  case spoiler = 0x8000
  /// payload indexes the links; the url is the handle without @
  case mention = 0x10000
  case hasPayload = 66608
}

@objc(NSCMarkdownExtensions)
public enum NSCMarkdownExtensions: Int32 {
  case tables = 1
  case footnotes = 2
  case strikethrough = 4
  case tasklists = 8
  case math = 16
  case alerts = 32
  case autolinks = 64
  case headingAttributes = 128
  case superscript = 0x100
  case `subscript` = 0x200
  case definitionLists = 0x400
  case wikilinks = 0x800
  case smartPunctuation = 0x1000
  case metadataBlocks = 0x2000
  case syntaxHighlight = 0x4000
  /// ||hidden||, not in ALL
  case spoilers = 0x8000
  /// @handle, not in ALL
  case mentions = 0x10000
  case gfm = 111
  case `default` = 16511
  /// negative values select DEFAULT
  case all = 32767
}

@objc(NSCMarkdownDocumentFlags)
public enum NSCMarkdownDocumentFlags: Int32 {
  case noRepair = 1
  /// text and offsets in UTF-8 bytes instead of UTF-16 units
  case utf8 = 2
  case singleThread = 4
}

/// Composer span styles above the inline style bits.
@objc(NSCMarkdownComposerMark)
public enum NSCMarkdownComposerMark: Int32 {
  case syntax = 0x20000
  case url = 0x40000
  case heading = 0x80000
  case quote = 0x100000
  case list = 0x200000
  case codeBlock = 0x400000
  case table = 0x800000
  case rule = 0x1000000
  case task = 0x2000000
  case checked = 0x4000000
  case metadata = 0x8000000
  case footnote = 0x10000000
}

/// Payload of TOKEN runs.
@objc(NSCMarkdownSyntaxToken)
public enum NSCMarkdownSyntaxToken: Int32 {
  case keyword = 1
  case string = 2
  case comment = 3
  case number = 4
  case type = 5
  case function = 6
  case constant = 7
  /// decorators, annotations, macros, preprocessor
  case attribute = 8
  /// object keys
  case property = 9
  case tag = 10
  case variable = 11
  case inserted = 12
  case deleted = 13
}

/// Path verbs; MOVE and LINE take one point, QUAD two, CUBIC three, CLOSE none.
@objc(NSCMarkdownMathVerb)
public enum NSCMarkdownMathVerb: Int32 {
  case move = 0
  case line = 1
  case quad = 2
  case cubic = 3
  case close = 4
}

@objc(NSCMarkdownMathPaint)
public enum NSCMarkdownMathPaint: Int32 {
  case fill = 1
  case stroke = 2
}

@objc(NSCMarkdownCommand)
public enum NSCMarkdownCommand: Int32 {
  case strong = 1
  case emphasis = 2
  case strike = 3
  case code = 4
  /// url is the destination; empty selects a placeholder
  case link = 5
  /// arg is the level, 0 removes
  case heading = 6
  case quote = 7
  case bullet = 8
  case ordered = 9
  case task = 10
  case codeBlock = 11
  /// continues or ends the list or quote at the cursor
  case newline = 12
  case toggleChecked = 13
  case indent = 14
  case outdent = 15
}

public enum NSCMarkdownSchema {
  /// alert kind in container flags bits 4..7
  public static let alertShift: Int32 = 4
  /// composer payload: heading level in bits 0..4, quote depth in 4..8
  public static let quoteShift: Int32 = 4
  public static let syntaxLight: [UInt32] = [0x000000, 0xCF222E, 0x0A3069, 0x6E7781, 0x0550AE, 0x953800, 0x8250DF, 0x0550AE, 0x6639BA, 0x0550AE, 0x116329, 0x953800, 0x116329, 0x82071E]
  public static let syntaxDark: [UInt32] = [0x000000, 0xFF7B72, 0xA5D6FF, 0x8B949E, 0x79C0FF, 0xFFA657, 0xD2A8FF, 0x79C0FF, 0xD2A8FF, 0x79C0FF, 0x7EE787, 0xFFA657, 0x7EE787, 0xFFA198]
}
