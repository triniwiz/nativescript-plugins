// Generated from src-native/schema/markdown.schema by generate.mjs; do not edit.

package io.github.triniwiz.plugins.markdown

object Layout {
  // Starts every op.
  object Op {
    const val SIZE = 4
    const val CODE = 0
  }

  // A block header, in INSERT (count of them) and UPDATE (one).
  object Header {
    const val SIZE = 16
    const val ID = 0
    const val KIND = 4
    const val LEVEL = 5
    const val FLAGS = 6
    // source bytes
    const val LENGTH = 8
    const val LINES = 12
  }

  // INSERT and REMOVE.
  object Span {
    const val SIZE = 8
    const val AT = 0
    const val COUNT = 4
  }

  // CONTENT, then COUNT container records, text, runs, links, lang and the table.
  object Content {
    const val SIZE = 12
    const val AT = 0
    const val ID = 4
    const val COUNT = 8
  }

  object Container {
    const val SIZE = 8
    const val KIND = 0
    const val FLAGS = 1
    const val DEPTH = 2
    const val NUMBER = 4
  }

  // Offsets in the stream's text units.
  object Run {
    const val SIZE = 16
    const val START = 0
    const val END = 4
    const val STYLE = 8
    const val PAYLOAD = 12
  }

  // Then COLUMNS align bytes, padded, a cell count and the cells.
  object Table {
    const val SIZE = 12
    const val COLUMNS = 0
    const val HEAD_ROWS = 4
    const val ROWS = 8
  }

  object Cell {
    const val SIZE = 16
    const val ROW = 0
    const val COL = 4
    const val START = 8
    const val END = 12
  }

  // APPEND: keeps the first KEEP_UNITS of text, KEEP_RUNS runs and KEEP_LINKS links, then the text
  // suffix, the new runs and the new links follow.
  object Append {
    const val SIZE = 20
    const val AT = 0
    const val ID = 4
    const val KEEP_UNITS = 8
    const val KEEP_RUNS = 12
    const val KEEP_LINKS = 16
  }

  // The Android view's theme buffer: write the fields, mark them in SET, then sync once.
  object Theme {
    const val SIZE = 40
    // bit i marks the i-th field after SET as given
    const val SET = 0
    // sp
    const val TEXT_SIZE = 4
    const val TEXT_COLOR = 8
    const val LINK_COLOR = 12
    const val CODE_TEXT_COLOR = 16
    const val CODE_BACKGROUND = 20
    const val QUOTE_BAR_COLOR = 24
    // pixels
    const val BLOCK_SPACING = 28
    const val MENTION_COLOR = 32
    const val SPOILER_COLOR = 36
  }

  // Laid out TeX, in em with y down from the top: ITEMS math_item records follow, each with its
  // verbs padded to 4 bytes, then its points as f32 x, y pairs.
  object Math {
    const val SIZE = 16
    const val WIDTH = 0
    // baseline to top
    const val HEIGHT = 4
    // baseline to bottom
    const val DEPTH = 8
    const val ITEMS = 12
  }

  object MathItem {
    const val SIZE = 20
    // math_paint
    const val KIND = 0
    // ARGB; 0 draws in the text color
    const val COLOR = 4
    // line width for STROKE, in em
    const val STROKE = 8
    const val VERBS = 12
    const val POINTS = 16
  }
}

object OpCode {
  const val RESET = 1
  const val INSERT = 2
  const val REMOVE = 3
  const val UPDATE = 4
  const val CONTENT = 5
  // content that keeps a prefix of what was last sent for the block
  const val APPEND = 6
}

object Kind {
  const val PARAGRAPH = 1
  const val HEADING = 2
  const val CODE = 3
  const val RULE = 4
  const val TABLE = 5
  const val HTML = 6
  const val MATH = 7
}

object BlockFlags {
  const val OPEN = 1
  const val TIGHT = 2
  // code blocks and tables split into several blocks
  const val FIRST_CHUNK = 4
  const val LAST_CHUNK = 8
  const val FENCED = 16
}

object ContainerKind {
  const val QUOTE = 1
  const val LIST_ITEM = 2
  const val FOOTNOTE = 3
}

object ContainerFlags {
  const val ORDERED = 1
  const val FIRST = 2
  const val TASK = 4
  const val CHECKED = 8
}

// In container flags from bit ALERT_SHIFT.
object Alert {
  const val NOTE = 1
  const val TIP = 2
  const val IMPORTANT = 3
  const val WARNING = 4
  const val CAUTION = 5
}

object Align {
  const val NONE = 0
  const val LEFT = 1
  const val CENTER = 2
  const val RIGHT = 3
}

object Style {
  const val STRONG = 1
  const val EMPHASIS = 2
  const val STRIKE = 4
  const val CODE = 8
  const val LINK = 16
  const val IMAGE = 32
  const val SUPERSCRIPT = 64
  const val SUBSCRIPT = 128
  const val MATH = 1 shl 8
  const val MATH_DISPLAY = 1 shl 9
  const val FOOTNOTE_REF = 1 shl 10
  const val UNDERLINE = 1 shl 11
  const val MARK = 1 shl 12
  const val HTML = 1 shl 13
  // code syntax; payload is a token kind
  const val TOKEN = 1 shl 14
  // payload numbers the spoilers in the block
  const val SPOILER = 1 shl 15
  // payload indexes the links; the url is the handle without @
  const val MENTION = 1 shl 16
  const val HAS_PAYLOAD = 66608
}

object Extensions {
  const val TABLES = 1
  const val FOOTNOTES = 2
  const val STRIKETHROUGH = 4
  const val TASKLISTS = 8
  const val MATH = 16
  const val ALERTS = 32
  const val AUTOLINKS = 64
  const val HEADING_ATTRIBUTES = 128
  const val SUPERSCRIPT = 1 shl 8
  const val SUBSCRIPT = 1 shl 9
  const val DEFINITION_LISTS = 1 shl 10
  const val WIKILINKS = 1 shl 11
  const val SMART_PUNCTUATION = 1 shl 12
  const val METADATA_BLOCKS = 1 shl 13
  const val SYNTAX_HIGHLIGHT = 1 shl 14
  // ||hidden||, not in ALL
  const val SPOILERS = 1 shl 15
  // @handle, not in ALL
  const val MENTIONS = 1 shl 16
  const val GFM = 111
  const val DEFAULT = 16511
  // negative values select DEFAULT
  const val ALL = 32767
}

object DocumentFlags {
  const val NO_REPAIR = 1
  // text and offsets in UTF-8 bytes instead of UTF-16 units
  const val UTF8 = 2
  const val SINGLE_THREAD = 4
}

// Composer span styles above the inline style bits.
object ComposerMark {
  const val SYNTAX = 1 shl 17
  const val URL = 1 shl 18
  const val HEADING = 1 shl 19
  const val QUOTE = 1 shl 20
  const val LIST = 1 shl 21
  const val CODE_BLOCK = 1 shl 22
  const val TABLE = 1 shl 23
  const val RULE = 1 shl 24
  const val TASK = 1 shl 25
  const val CHECKED = 1 shl 26
  const val METADATA = 1 shl 27
  const val FOOTNOTE = 1 shl 28
}

// Payload of TOKEN runs.
object SyntaxToken {
  const val KEYWORD = 1
  const val STRING = 2
  const val COMMENT = 3
  const val NUMBER = 4
  const val TYPE = 5
  const val FUNCTION = 6
  const val CONSTANT = 7
  // decorators, annotations, macros, preprocessor
  const val ATTRIBUTE = 8
  // object keys
  const val PROPERTY = 9
  const val TAG = 10
  const val VARIABLE = 11
  const val INSERTED = 12
  const val DELETED = 13
}

// Path verbs; MOVE and LINE take one point, QUAD two, CUBIC three, CLOSE none.
object MathVerb {
  const val MOVE = 0
  const val LINE = 1
  const val QUAD = 2
  const val CUBIC = 3
  const val CLOSE = 4
}

object MathPaint {
  const val FILL = 1
  const val STROKE = 2
}

object Command {
  const val STRONG = 1
  const val EMPHASIS = 2
  const val STRIKE = 3
  const val CODE = 4
  // url is the destination; empty selects a placeholder
  const val LINK = 5
  // arg is the level, 0 removes
  const val HEADING = 6
  const val QUOTE = 7
  const val BULLET = 8
  const val ORDERED = 9
  const val TASK = 10
  const val CODE_BLOCK = 11
  // continues or ends the list or quote at the cursor
  const val NEWLINE = 12
  const val TOGGLE_CHECKED = 13
  const val INDENT = 14
  const val OUTDENT = 15
}

object SchemaConst {
  // alert kind in container flags bits 4..7
  const val ALERT_SHIFT = 4
  // composer payload: heading level in bits 0..4, quote depth in 4..8
  const val QUOTE_SHIFT = 4
}

object Palette {
  @JvmField val SYNTAX_LIGHT = intArrayOf(0x000000, 0xCF222E, 0x0A3069, 0x6E7781, 0x0550AE, 0x953800, 0x8250DF, 0x0550AE, 0x6639BA, 0x0550AE, 0x116329, 0x953800, 0x116329, 0x82071E)
  @JvmField val SYNTAX_DARK = intArrayOf(0x000000, 0xFF7B72, 0xA5D6FF, 0x8B949E, 0x79C0FF, 0xFFA657, 0xD2A8FF, 0x79C0FF, 0xD2A8FF, 0x79C0FF, 0x7EE787, 0xFFA657, 0x7EE787, 0xFFA198)
}
