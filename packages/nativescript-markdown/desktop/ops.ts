// Op stream reader for markdown.node (core/src/encode.rs), mirroring Ops.kt. Every u32 in the
// stream is 4-byte aligned, so fields are read through cached Int32Array/Uint8Array views.
// Plain erasable TypeScript: the desktop tests import it directly with Node's type stripping.

import { DocumentFlags, Layout, OpCode } from '../schema';

export { BlockFlags, ContainerFlags, ContainerKind, DocumentFlags, Kind, Style } from '../schema';

/** The handle functions markdown.node exports. */
export interface NativeMarkdown {
	create(owner: object, extensions: number, flags: number): unknown;
	dispose(handle: unknown): void;
	append(handle: unknown, chunk: string, commit: boolean): void;
	setText(handle: unknown, text: string, finished: boolean): void;
	commit(handle: unknown): void;
	finish(handle: unknown): void;
	clear(handle: unknown): void;
	setWindow(handle: unknown, first: number, last: number): void;
	length(handle: unknown): number;
	/** Generation in the high bits, byte length in the low 32. */
	flush(handle: unknown): number;
	buffer(handle: unknown): ArrayBuffer;
	text(handle: unknown, offset: number, units: number): string;
	/** TeX laid out as paths in the `math` record format; null when it doesn't parse. */
	math(tex: string, display: boolean): ArrayBuffer | null;
	/** Linux: a math widget (address), drawing over `label`'s reserved spaces when given. */
	gtkMath?(label?: bigint): bigint;
	/** Linux: the math to draw; `indexes` are placeholder byte offsets, `| MATH_DISPLAY` for display style. */
	gtkMathSet?(widget: bigint, color: number, size: number, indexes: Uint32Array, texs: string[]): void;
	/** Linux: whether the TeX parses. */
	gtkMathOk?(tex: string, display: boolean): boolean;
	MATH_DISPLAY?: number;
	MarkdownComposer: new () => NativeComposer;
}

export interface NativeComposer {
	/** count, prefix, suffix, dirtyStart, dirtyEnd, then start, end, style, payload per span. */
	set(text: string): Int32Array;
	edit(start: number, oldEnd: number, text: string, newLength: number): Int32Array | null;
	command(selStart: number, selEnd: number, command: number, arg: number, url: string): { start: number; end: number; text: string; selStart: number; selEnd: number } | null;
	readonly markdown: string;
}

export interface OpsListener {
	onReset?(): void;
	onInserted?(at: number, count: number): void;
	onRemoved?(at: number, count: number): void;
	onHeaderChanged?(at: number): void;
	onContent?(at: number): void;
	/** Content kept its first `keepUnits` units and `keepRuns` runs and changed after them. */
	onAppended?(at: number, keepUnits: number, keepRuns: number): void;
}

const HEADER = Layout.header.SIZE;
const EMPTY = new Int32Array(0);
const EMPTY_STRINGS: string[] = [];

export class TableData {
	aligns: Uint8Array;
	headRows: number;
	rows: number;
	cells: Int32Array;

	constructor(aligns: Uint8Array, headRows: number, rows: number, cells: Int32Array) {
		this.aligns = aligns;
		this.headRows = headRows;
		this.rows = rows;
		/** row, col, start, end per cell. */
		this.cells = cells;
	}
}

export class Content {
	text: string;
	runs: Int32Array;
	urls: string[];
	titles: string[];
	lang: string | null;
	table: TableData | null;
	/** Length of `text` in the stream's units: UTF-8 bytes or UTF-16 units. */
	units = 0;

	constructor(text: string, runs: Int32Array, urls: string[], titles: string[], lang: string | null, table: TableData | null) {
		this.text = text;
		/** start, end, style, payload per run, in the text's units. */
		this.runs = runs;
		this.urls = urls;
		this.titles = titles;
		this.lang = lang;
		this.table = table;
	}
}

export class Block {
	id: number;
	kind: number;
	level: number;
	flags: number;
	size: number;
	lines: number;
	containers: Int32Array;
	content: Content | null;
	/** Owned by views: whatever they built from `content`, dropped whenever it changes. */
	rendered: unknown;

	constructor(id: number, kind: number, level: number, flags: number, size: number, lines: number) {
		this.id = id;
		this.kind = kind;
		this.level = level;
		this.flags = flags;
		this.size = size;
		this.lines = lines;
		/** kind | flags << 8 | depth << 16, then number, per container. */
		this.containers = EMPTY;
		this.content = null;
		this.rendered = null;
	}
}

/** Strings are built natively (`native.text`), which beats TextDecoder and fromCharCode. */
export class OpsReader {
	native: NativeMarkdown;
	handle: unknown;
	utf8: boolean;
	blocks: Block[];
	u8: Uint8Array;
	i32: Int32Array;
	cursor: number;
	units: number;

	constructor(native: NativeMarkdown, handle: unknown, utf8 = false) {
		this.native = native;
		this.handle = handle;
		this.utf8 = utf8;
		this.blocks = [];
		this.u8 = null;
		this.i32 = null;
		this.cursor = 0;
		this.units = 0;
	}

	onNewBuffer(buffer: ArrayBuffer) {
		this.u8 = new Uint8Array(buffer);
		this.i32 = new Int32Array(buffer);
	}

	/** Applies `length` bytes of ops; `listener` may implement onReset, onInserted, onRemoved, onHeaderChanged, onContent and onAppended. */
	apply(length: number, listener?: OpsListener) {
		const i32 = this.i32;
		const u8 = this.u8;
		const blocks = this.blocks;
		let p = 0;
		while (p < length) {
			const op = u8[p];
			p += 4;
			switch (op) {
				case OpCode.RESET:
					blocks.length = 0;
					if (listener !== undefined) listener.onReset?.();
					break;
				case OpCode.INSERT: {
					const at = i32[p >> 2];
					const n = i32[(p >> 2) + 1];
					p += 8;
					const len = blocks.length;
					if (at === len) {
						for (let i = 0; i < n; i++, p += HEADER) blocks.push(this.header(p));
					} else if (n === 1) {
						blocks.splice(at, 0, this.header(p));
						p += HEADER;
					} else {
						blocks.length = len + n;
						blocks.copyWithin(at + n, at, len);
						for (let i = 0; i < n; i++, p += HEADER) blocks[at + i] = this.header(p);
					}
					if (listener !== undefined) listener.onInserted?.(at, n);
					break;
				}
				case OpCode.REMOVE: {
					const at = i32[p >> 2];
					const n = i32[(p >> 2) + 1];
					p += 8;
					if (at + n < blocks.length) blocks.copyWithin(at, at + n);
					blocks.length -= n;
					if (listener !== undefined) listener.onRemoved?.(at, n);
					break;
				}
				case OpCode.UPDATE: {
					const at = i32[p >> 2];
					const id = i32[(p >> 2) + 1];
					const old = blocks[at];
					if (old.id !== id) {
						blocks[at] = this.header(p + 4);
					} else {
						const q = p + 4;
						old.kind = u8[q + 4];
						old.level = u8[q + 5];
						old.flags = u8[q + 6] | (u8[q + 7] << 8);
						old.size = i32[(q >> 2) + 2];
						old.lines = i32[(q >> 2) + 3];
					}
					p += 4 + HEADER;
					if (listener !== undefined) listener.onHeaderChanged?.(at);
					break;
				}
				case OpCode.CONTENT: {
					const at = i32[p >> 2];
					const nc = i32[(p >> 2) + 2];
					p += 12;
					let containers = EMPTY;
					if (nc !== 0) {
						containers = i32.slice(p >> 2, (p >> 2) + nc * 2);
						p += nc * 8;
					}
					const content = this.content(p);
					p = this.cursor;
					const block = blocks[at];
					block.containers = containers;
					block.content = content;
					block.rendered = null;
					if (listener !== undefined) listener.onContent?.(at);
					break;
				}
				case OpCode.APPEND: {
					const w = p >> 2;
					const at = i32[w];
					const keepUnits = i32[w + 2];
					const keepRuns = i32[w + 3];
					const keepLinks = i32[w + 4];
					this.cursor = p + Layout.append.SIZE;
					const block = blocks[at];
					const c = block.content;
					const keep = this.utf8 ? charIndex(c.text, c.units, keepUnits) : keepUnits;
					c.text = c.text.slice(0, keep) + this.text();
					c.units = keepUnits + this.units;
					let r = this.cursor >> 2;
					const nr = i32[r];
					if (nr !== 0 || keepRuns * 4 !== c.runs.length) {
						const runs = new Int32Array(keepRuns * 4 + nr * 4);
						runs.set(c.runs.subarray(0, keepRuns * 4));
						runs.set(i32.subarray(r + 1, r + 1 + nr * 4), keepRuns * 4);
						c.runs = runs;
					}
					this.cursor += 4 + nr * 16;
					const nl = i32[this.cursor >> 2];
					this.cursor += 4;
					if (nl !== 0 || keepLinks !== c.urls.length) {
						const urls = c.urls.slice(0, keepLinks);
						const titles = c.titles.slice(0, keepLinks);
						for (let i = 0; i < nl; i++) {
							urls.push(this.text());
							titles.push(this.text());
						}
						c.urls = urls;
						c.titles = titles;
					}
					p = this.cursor;
					block.rendered = null;
					if (listener !== undefined) {
						if (listener.onAppended !== undefined) listener.onAppended(at, keepUnits, keepRuns);
						else listener.onContent?.(at);
					}
					break;
				}
				default:
					throw new Error(`bad op ${op} at ${p - 4}`);
			}
		}
	}

	header(p: number): Block {
		const u8 = this.u8;
		const w = p >> 2;
		return new Block(this.i32[w], u8[p + 4], u8[p + 5], u8[p + 6] | (u8[p + 7] << 8), this.i32[w + 2], this.i32[w + 3]);
	}

	text(): string {
		const p = this.cursor;
		const n = this.i32[p >> 2];
		this.units = n;
		if (n === 0) {
			this.cursor = p + 4;
			return '';
		}
		this.cursor = (p + 4 + (this.utf8 ? n : n * 2) + 3) & ~3;
		return this.native.text(this.handle, p + 4, n);
	}

	content(start: number): Content {
		const i32 = this.i32;
		this.cursor = start;
		const text = this.text();
		const units = this.units;
		let w = this.cursor >> 2;
		const nr = i32[w];
		const runs = nr === 0 ? EMPTY : i32.slice(w + 1, w + 1 + nr * 4);
		this.cursor += 4 + nr * 16;
		const nl = i32[this.cursor >> 2];
		this.cursor += 4;
		let urls = EMPTY_STRINGS;
		let titles = EMPTY_STRINGS;
		if (nl !== 0) {
			urls = new Array(nl);
			titles = new Array(nl);
			for (let i = 0; i < nl; i++) {
				urls[i] = this.text();
				titles[i] = this.text();
			}
		}
		const lang = this.text() || null;
		w = this.cursor >> 2;
		const cols = i32[w];
		this.cursor += 4;
		let table: TableData | null = null;
		if (cols > 0) {
			const head = i32[w + 1];
			const rows = i32[w + 2];
			const a = this.cursor + 8;
			const aligns = this.u8.slice(a, a + cols);
			this.cursor = (a + cols + 3) & ~3;
			w = this.cursor >> 2;
			const n = i32[w];
			const cells = i32.slice(w + 1, w + 1 + n * 4);
			this.cursor += 4 + n * 16;
			table = new TableData(aligns, head, rows, cells);
		}
		const content = new Content(text, runs, urls, titles, lang, table);
		content.units = units;
		return content;
	}
}

/** The UTF-16 index of UTF-8 byte offset `bytes` in `s`, which is `total` bytes long; walks back from the end. */
function charIndex(s: string, total: number, bytes: number): number {
	let i = s.length;
	let b = total;
	while (b > bytes) {
		const c = s.charCodeAt(--i);
		if (c < 0x80) b -= 1;
		else if (c < 0x800) b -= 2;
		else if (c >= 0xdc00 && c < 0xe000) {
			b -= 4;
			i--;
		} else b -= 3;
	}
	return i;
}

/** Mirrors MarkdownDocument.kt over markdown.node's handle functions. */
export class MarkdownDocument {
	native: NativeMarkdown;
	handle: unknown;
	reader: OpsReader;
	generation: number;

	constructor(native: NativeMarkdown, extensions = -1, flags = 0) {
		this.native = native;
		this.handle = native.create(this, extensions, flags);
		this.reader = new OpsReader(native, this.handle, (flags & DocumentFlags.UTF8) !== 0);
		this.generation = -1;
	}

	get blocks(): Block[] {
		return this.reader.blocks;
	}

	/** `commit = false` buffers the text until the next commit, append or finish. */
	append(chunk: string, commit = true) {
		this.native.append(this.handle, chunk, commit);
	}

	commit() {
		this.native.commit(this.handle);
	}

	finish() {
		this.native.finish(this.handle);
	}

	clear() {
		this.native.clear(this.handle);
	}

	setText(text: string, finished = true) {
		this.native.setText(this.handle, text, finished);
	}

	/** `last < 0` follows the end of the document. */
	setWindow(first: number, last: number) {
		this.native.setWindow(this.handle, first, last);
	}

	get length(): number {
		return this.native.length(this.handle);
	}

	/** Pulls pending ops into `blocks`; returns the number of bytes read. */
	flush(listener?: OpsListener): number {
		const r = this.native.flush(this.handle);
		const len = r >>> 0;
		if (len === 0) return 0;
		const gen = r - len;
		if (gen !== this.generation) {
			this.reader.onNewBuffer(this.native.buffer(this.handle));
			this.generation = gen;
		}
		this.reader.apply(len, listener);
		return len;
	}

	/** Frees the native document now rather than when this object is collected. */
	dispose() {
		this.native.dispose(this.handle);
		this.generation = -1;
	}
}
