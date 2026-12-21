//! Generated from src-native/schema/markdown.schema by generate.mjs; do not edit.

pub mod layout {
    /// Starts every op.
    pub mod op {
        pub const SIZE: usize = 4;
        pub const CODE: usize = 0;
    }
    /// A block header, in INSERT (count of them) and UPDATE (one).
    pub mod header {
        pub const SIZE: usize = 16;
        pub const ID: usize = 0;
        pub const KIND: usize = 4;
        pub const LEVEL: usize = 5;
        pub const FLAGS: usize = 6;
        /// source bytes
        pub const LENGTH: usize = 8;
        pub const LINES: usize = 12;
    }
    /// INSERT and REMOVE.
    pub mod span {
        pub const SIZE: usize = 8;
        pub const AT: usize = 0;
        pub const COUNT: usize = 4;
    }
    /// CONTENT, then COUNT container records, text, runs, links, lang and the table.
    pub mod content {
        pub const SIZE: usize = 12;
        pub const AT: usize = 0;
        pub const ID: usize = 4;
        pub const COUNT: usize = 8;
    }
    pub mod container {
        pub const SIZE: usize = 8;
        pub const KIND: usize = 0;
        pub const FLAGS: usize = 1;
        pub const DEPTH: usize = 2;
        pub const NUMBER: usize = 4;
    }
    /// Offsets in the stream's text units.
    pub mod run {
        pub const SIZE: usize = 16;
        pub const START: usize = 0;
        pub const END: usize = 4;
        pub const STYLE: usize = 8;
        pub const PAYLOAD: usize = 12;
    }
    /// Then COLUMNS align bytes, padded, a cell count and the cells.
    pub mod table {
        pub const SIZE: usize = 12;
        pub const COLUMNS: usize = 0;
        pub const HEAD_ROWS: usize = 4;
        pub const ROWS: usize = 8;
    }
    pub mod cell {
        pub const SIZE: usize = 16;
        pub const ROW: usize = 0;
        pub const COL: usize = 4;
        pub const START: usize = 8;
        pub const END: usize = 12;
    }
    /// APPEND: keeps the first KEEP_UNITS of text, KEEP_RUNS runs and KEEP_LINKS links, then the text
    /// suffix, the new runs and the new links follow.
    pub mod append {
        pub const SIZE: usize = 20;
        pub const AT: usize = 0;
        pub const ID: usize = 4;
        pub const KEEP_UNITS: usize = 8;
        pub const KEEP_RUNS: usize = 12;
        pub const KEEP_LINKS: usize = 16;
    }
    /// The Android view's theme buffer: write the fields, mark them in SET, then sync once.
    pub mod theme {
        pub const SIZE: usize = 40;
        /// bit i marks the i-th field after SET as given
        pub const SET: usize = 0;
        /// sp
        pub const TEXT_SIZE: usize = 4;
        pub const TEXT_COLOR: usize = 8;
        pub const LINK_COLOR: usize = 12;
        pub const CODE_TEXT_COLOR: usize = 16;
        pub const CODE_BACKGROUND: usize = 20;
        pub const QUOTE_BAR_COLOR: usize = 24;
        /// pixels
        pub const BLOCK_SPACING: usize = 28;
        pub const MENTION_COLOR: usize = 32;
        pub const SPOILER_COLOR: usize = 36;
    }
    /// Laid out TeX, in em with y down from the top: ITEMS math_item records follow, each with its
    /// verbs padded to 4 bytes, then its points as f32 x, y pairs.
    pub mod math {
        pub const SIZE: usize = 16;
        pub const WIDTH: usize = 0;
        /// baseline to top
        pub const HEIGHT: usize = 4;
        /// baseline to bottom
        pub const DEPTH: usize = 8;
        pub const ITEMS: usize = 12;
    }
    pub mod math_item {
        pub const SIZE: usize = 20;
        /// math_paint
        pub const KIND: usize = 0;
        /// ARGB; 0 draws in the text color
        pub const COLOR: usize = 4;
        /// line width for STROKE, in em
        pub const STROKE: usize = 8;
        pub const VERBS: usize = 12;
        pub const POINTS: usize = 16;
    }
}

pub mod op {
    pub const RESET: u8 = 1;
    pub const INSERT: u8 = 2;
    pub const REMOVE: u8 = 3;
    pub const UPDATE: u8 = 4;
    pub const CONTENT: u8 = 5;
    /// content that keeps a prefix of what was last sent for the block
    pub const APPEND: u8 = 6;
}

pub mod kind {
    pub const PARAGRAPH: u8 = 1;
    pub const HEADING: u8 = 2;
    pub const CODE: u8 = 3;
    pub const RULE: u8 = 4;
    pub const TABLE: u8 = 5;
    pub const HTML: u8 = 6;
    pub const MATH: u8 = 7;
}

pub mod leaf_flags {
    pub const OPEN: u16 = 1;
    pub const TIGHT: u16 = 2;
    /// code blocks and tables split into several blocks
    pub const FIRST_CHUNK: u16 = 4;
    pub const LAST_CHUNK: u16 = 8;
    pub const FENCED: u16 = 16;
}

pub mod container {
    pub const QUOTE: u8 = 1;
    pub const LIST_ITEM: u8 = 2;
    pub const FOOTNOTE: u8 = 3;
}

pub mod container_flags {
    pub const ORDERED: u8 = 1;
    pub const FIRST: u8 = 2;
    pub const TASK: u8 = 4;
    pub const CHECKED: u8 = 8;
}

/// In container flags from bit ALERT_SHIFT.
pub mod alert {
    pub const NOTE: u8 = 1;
    pub const TIP: u8 = 2;
    pub const IMPORTANT: u8 = 3;
    pub const WARNING: u8 = 4;
    pub const CAUTION: u8 = 5;
}

pub mod align {
    pub const NONE: u8 = 0;
    pub const LEFT: u8 = 1;
    pub const CENTER: u8 = 2;
    pub const RIGHT: u8 = 3;
}

pub mod style {
    pub const STRONG: u32 = 1;
    pub const EMPHASIS: u32 = 2;
    pub const STRIKE: u32 = 4;
    pub const CODE: u32 = 8;
    pub const LINK: u32 = 16;
    pub const IMAGE: u32 = 32;
    pub const SUPERSCRIPT: u32 = 64;
    pub const SUBSCRIPT: u32 = 128;
    pub const MATH: u32 = 1 << 8;
    pub const MATH_DISPLAY: u32 = 1 << 9;
    pub const FOOTNOTE_REF: u32 = 1 << 10;
    pub const UNDERLINE: u32 = 1 << 11;
    pub const MARK: u32 = 1 << 12;
    pub const HTML: u32 = 1 << 13;
    /// code syntax; payload is a token kind
    pub const TOKEN: u32 = 1 << 14;
    /// payload numbers the spoilers in the block
    pub const SPOILER: u32 = 1 << 15;
    /// payload indexes the links; the url is the handle without @
    pub const MENTION: u32 = 1 << 16;
    pub const HAS_PAYLOAD: u32 = 66608;
}

impl crate::walk::Extensions {
    pub const TABLES: u32 = 1;
    pub const FOOTNOTES: u32 = 2;
    pub const STRIKETHROUGH: u32 = 4;
    pub const TASKLISTS: u32 = 8;
    pub const MATH: u32 = 16;
    pub const ALERTS: u32 = 32;
    pub const AUTOLINKS: u32 = 64;
    pub const HEADING_ATTRIBUTES: u32 = 128;
    pub const SUPERSCRIPT: u32 = 1 << 8;
    pub const SUBSCRIPT: u32 = 1 << 9;
    pub const DEFINITION_LISTS: u32 = 1 << 10;
    pub const WIKILINKS: u32 = 1 << 11;
    pub const SMART_PUNCTUATION: u32 = 1 << 12;
    pub const METADATA_BLOCKS: u32 = 1 << 13;
    pub const SYNTAX_HIGHLIGHT: u32 = 1 << 14;
    /// ||hidden||, not in ALL
    pub const SPOILERS: u32 = 1 << 15;
    /// @handle, not in ALL
    pub const MENTIONS: u32 = 1 << 16;
    pub const GFM: u32 = 111;
    pub const DEFAULT: u32 = 16511;
    /// negative values select DEFAULT
    pub const ALL: u32 = 32767;
}

pub mod document_flags {
    pub const NO_REPAIR: i32 = 1;
    /// text and offsets in UTF-8 bytes instead of UTF-16 units
    pub const UTF8: i32 = 2;
    pub const SINGLE_THREAD: i32 = 4;
}

/// Composer span styles above the inline style bits.
pub mod mark {
    pub const SYNTAX: u32 = 1 << 17;
    pub const URL: u32 = 1 << 18;
    pub const HEADING: u32 = 1 << 19;
    pub const QUOTE: u32 = 1 << 20;
    pub const LIST: u32 = 1 << 21;
    pub const CODE_BLOCK: u32 = 1 << 22;
    pub const TABLE: u32 = 1 << 23;
    pub const RULE: u32 = 1 << 24;
    pub const TASK: u32 = 1 << 25;
    pub const CHECKED: u32 = 1 << 26;
    pub const METADATA: u32 = 1 << 27;
    pub const FOOTNOTE: u32 = 1 << 28;
}

/// Payload of TOKEN runs.
pub mod token {
    pub const KEYWORD: u8 = 1;
    pub const STRING: u8 = 2;
    pub const COMMENT: u8 = 3;
    pub const NUMBER: u8 = 4;
    pub const TYPE: u8 = 5;
    pub const FUNCTION: u8 = 6;
    pub const CONSTANT: u8 = 7;
    /// decorators, annotations, macros, preprocessor
    pub const ATTRIBUTE: u8 = 8;
    /// object keys
    pub const PROPERTY: u8 = 9;
    pub const TAG: u8 = 10;
    pub const VARIABLE: u8 = 11;
    pub const INSERTED: u8 = 12;
    pub const DELETED: u8 = 13;
}

/// Path verbs; MOVE and LINE take one point, QUAD two, CUBIC three, CLOSE none.
pub mod math_verb {
    pub const MOVE: u8 = 0;
    pub const LINE: u8 = 1;
    pub const QUAD: u8 = 2;
    pub const CUBIC: u8 = 3;
    pub const CLOSE: u8 = 4;
}

pub mod math_paint {
    pub const FILL: u8 = 1;
    pub const STROKE: u8 = 2;
}

pub mod cmd {
    pub const STRONG: u32 = 1;
    pub const EMPHASIS: u32 = 2;
    pub const STRIKE: u32 = 3;
    pub const CODE: u32 = 4;
    /// url is the destination; empty selects a placeholder
    pub const LINK: u32 = 5;
    /// arg is the level, 0 removes
    pub const HEADING: u32 = 6;
    pub const QUOTE: u32 = 7;
    pub const BULLET: u32 = 8;
    pub const ORDERED: u32 = 9;
    pub const TASK: u32 = 10;
    pub const CODE_BLOCK: u32 = 11;
    /// continues or ends the list or quote at the cursor
    pub const NEWLINE: u32 = 12;
    pub const TOGGLE_CHECKED: u32 = 13;
    pub const INDENT: u32 = 14;
    pub const OUTDENT: u32 = 15;
}

/// alert kind in container flags bits 4..7
pub const ALERT_SHIFT: u8 = 4;
/// composer payload: heading level in bits 0..4, quote depth in 4..8
pub const QUOTE_SHIFT: u32 = 4;

pub const SYNTAX_LIGHT: [u32; 14] = [0x000000, 0xCF222E, 0x0A3069, 0x6E7781, 0x0550AE, 0x953800, 0x8250DF, 0x0550AE, 0x6639BA, 0x0550AE, 0x116329, 0x953800, 0x116329, 0x82071E];

pub const SYNTAX_DARK: [u32; 14] = [0x000000, 0xFF7B72, 0xA5D6FF, 0x8B949E, 0x79C0FF, 0xFFA657, 0xD2A8FF, 0x79C0FF, 0xD2A8FF, 0x79C0FF, 0x7EE787, 0xFFA657, 0x7EE787, 0xFFA198];
