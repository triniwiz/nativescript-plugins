// Generated from src-native/schema/markdown.schema by generate.mjs; do not edit.

export const Layout = {
	// Starts every op.
	op: {
		SIZE: 4,
		CODE: 0,
	},
	// A block header, in INSERT (count of them) and UPDATE (one).
	header: {
		SIZE: 16,
		ID: 0,
		KIND: 4,
		LEVEL: 5,
		FLAGS: 6,
		// source bytes
		LENGTH: 8,
		LINES: 12,
	},
	// INSERT and REMOVE.
	span: {
		SIZE: 8,
		AT: 0,
		COUNT: 4,
	},
	// CONTENT, then COUNT container records, text, runs, links, lang and the table.
	content: {
		SIZE: 12,
		AT: 0,
		ID: 4,
		COUNT: 8,
	},
	container: {
		SIZE: 8,
		KIND: 0,
		FLAGS: 1,
		DEPTH: 2,
		NUMBER: 4,
	},
	// Offsets in the stream's text units.
	run: {
		SIZE: 16,
		START: 0,
		END: 4,
		STYLE: 8,
		PAYLOAD: 12,
	},
	// Then COLUMNS align bytes, padded, a cell count and the cells.
	table: {
		SIZE: 12,
		COLUMNS: 0,
		HEAD_ROWS: 4,
		ROWS: 8,
	},
	cell: {
		SIZE: 16,
		ROW: 0,
		COL: 4,
		START: 8,
		END: 12,
	},
	// APPEND: keeps the first KEEP_UNITS of text, KEEP_RUNS runs and KEEP_LINKS links, then the text
	// suffix, the new runs and the new links follow.
	append: {
		SIZE: 20,
		AT: 0,
		ID: 4,
		KEEP_UNITS: 8,
		KEEP_RUNS: 12,
		KEEP_LINKS: 16,
	},
	// The Android view's theme buffer: write the fields, mark them in SET, then sync once.
	theme: {
		SIZE: 40,
		// bit i marks the i-th field after SET as given
		SET: 0,
		// sp
		TEXT_SIZE: 4,
		TEXT_COLOR: 8,
		LINK_COLOR: 12,
		CODE_TEXT_COLOR: 16,
		CODE_BACKGROUND: 20,
		QUOTE_BAR_COLOR: 24,
		// pixels
		BLOCK_SPACING: 28,
		MENTION_COLOR: 32,
		SPOILER_COLOR: 36,
	},
	// Laid out TeX, in em with y down from the top: ITEMS math_item records follow, each with its
	// verbs padded to 4 bytes, then its points as f32 x, y pairs.
	math: {
		SIZE: 16,
		WIDTH: 0,
		// baseline to top
		HEIGHT: 4,
		// baseline to bottom
		DEPTH: 8,
		ITEMS: 12,
	},
	math_item: {
		SIZE: 20,
		// math_paint
		KIND: 0,
		// ARGB; 0 draws in the text color
		COLOR: 4,
		// line width for STROKE, in em
		STROKE: 8,
		VERBS: 12,
		POINTS: 16,
	},
} as const;

export const OpCode = {
	RESET: 1,
	INSERT: 2,
	REMOVE: 3,
	UPDATE: 4,
	CONTENT: 5,
	// content that keeps a prefix of what was last sent for the block
	APPEND: 6,
} as const;

export const Kind = {
	PARAGRAPH: 1,
	HEADING: 2,
	CODE: 3,
	RULE: 4,
	TABLE: 5,
	HTML: 6,
	MATH: 7,
} as const;

export const BlockFlags = {
	OPEN: 1,
	TIGHT: 2,
	// code blocks and tables split into several blocks
	FIRST_CHUNK: 4,
	LAST_CHUNK: 8,
	FENCED: 16,
} as const;

export const ContainerKind = {
	QUOTE: 1,
	LIST_ITEM: 2,
	FOOTNOTE: 3,
} as const;

export const ContainerFlags = {
	ORDERED: 1,
	FIRST: 2,
	TASK: 4,
	CHECKED: 8,
} as const;

/**
 * In container flags from bit ALERT_SHIFT.
 */
export const Alert = {
	NOTE: 1,
	TIP: 2,
	IMPORTANT: 3,
	WARNING: 4,
	CAUTION: 5,
} as const;

export const Align = {
	NONE: 0,
	LEFT: 1,
	CENTER: 2,
	RIGHT: 3,
} as const;

export const Style = {
	STRONG: 1,
	EMPHASIS: 2,
	STRIKE: 4,
	CODE: 8,
	LINK: 16,
	IMAGE: 32,
	SUPERSCRIPT: 64,
	SUBSCRIPT: 128,
	MATH: 1 << 8,
	MATH_DISPLAY: 1 << 9,
	FOOTNOTE_REF: 1 << 10,
	UNDERLINE: 1 << 11,
	MARK: 1 << 12,
	HTML: 1 << 13,
	// code syntax; payload is a token kind
	TOKEN: 1 << 14,
	// payload numbers the spoilers in the block
	SPOILER: 1 << 15,
	// payload indexes the links; the url is the handle without @
	MENTION: 1 << 16,
	HAS_PAYLOAD: 66608,
} as const;

export const Extensions = {
	TABLES: 1,
	FOOTNOTES: 2,
	STRIKETHROUGH: 4,
	TASKLISTS: 8,
	MATH: 16,
	ALERTS: 32,
	AUTOLINKS: 64,
	HEADING_ATTRIBUTES: 128,
	SUPERSCRIPT: 1 << 8,
	SUBSCRIPT: 1 << 9,
	DEFINITION_LISTS: 1 << 10,
	WIKILINKS: 1 << 11,
	SMART_PUNCTUATION: 1 << 12,
	METADATA_BLOCKS: 1 << 13,
	SYNTAX_HIGHLIGHT: 1 << 14,
	// ||hidden||, not in ALL
	SPOILERS: 1 << 15,
	// @handle, not in ALL
	MENTIONS: 1 << 16,
	GFM: 111,
	DEFAULT: 16511,
	// negative values select DEFAULT
	ALL: 32767,
} as const;

export const DocumentFlags = {
	NO_REPAIR: 1,
	// text and offsets in UTF-8 bytes instead of UTF-16 units
	UTF8: 2,
	SINGLE_THREAD: 4,
} as const;

/**
 * Composer span styles above the inline style bits.
 */
export const ComposerMark = {
	SYNTAX: 1 << 17,
	URL: 1 << 18,
	HEADING: 1 << 19,
	QUOTE: 1 << 20,
	LIST: 1 << 21,
	CODE_BLOCK: 1 << 22,
	TABLE: 1 << 23,
	RULE: 1 << 24,
	TASK: 1 << 25,
	CHECKED: 1 << 26,
	METADATA: 1 << 27,
	FOOTNOTE: 1 << 28,
} as const;

/**
 * Payload of TOKEN runs.
 */
export const SyntaxToken = {
	KEYWORD: 1,
	STRING: 2,
	COMMENT: 3,
	NUMBER: 4,
	TYPE: 5,
	FUNCTION: 6,
	CONSTANT: 7,
	// decorators, annotations, macros, preprocessor
	ATTRIBUTE: 8,
	// object keys
	PROPERTY: 9,
	TAG: 10,
	VARIABLE: 11,
	INSERTED: 12,
	DELETED: 13,
} as const;

/**
 * Path verbs; MOVE and LINE take one point, QUAD two, CUBIC three, CLOSE none.
 */
export const MathVerb = {
	MOVE: 0,
	LINE: 1,
	QUAD: 2,
	CUBIC: 3,
	CLOSE: 4,
} as const;

export const MathPaint = {
	FILL: 1,
	STROKE: 2,
} as const;

export const Command = {
	STRONG: 1,
	EMPHASIS: 2,
	STRIKE: 3,
	CODE: 4,
	// url is the destination; empty selects a placeholder
	LINK: 5,
	// arg is the level, 0 removes
	HEADING: 6,
	QUOTE: 7,
	BULLET: 8,
	ORDERED: 9,
	TASK: 10,
	CODE_BLOCK: 11,
	// continues or ends the list or quote at the cursor
	NEWLINE: 12,
	TOGGLE_CHECKED: 13,
	INDENT: 14,
	OUTDENT: 15,
} as const;

// alert kind in container flags bits 4..7
export const ALERT_SHIFT = 4;
// composer payload: heading level in bits 0..4, quote depth in 4..8
export const QUOTE_SHIFT = 4;

export const SYNTAX_LIGHT = [0x000000, 0xCF222E, 0x0A3069, 0x6E7781, 0x0550AE, 0x953800, 0x8250DF, 0x0550AE, 0x6639BA, 0x0550AE, 0x116329, 0x953800, 0x116329, 0x82071E] as const;

export const SYNTAX_DARK = [0x000000, 0xFF7B72, 0xA5D6FF, 0x8B949E, 0x79C0FF, 0xFFA657, 0xD2A8FF, 0x79C0FF, 0xD2A8FF, 0x79C0FF, 0x7EE787, 0xFFA657, 0x7EE787, 0xFFA198] as const;
