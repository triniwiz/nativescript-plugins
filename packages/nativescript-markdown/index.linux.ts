import { Application, Color, CoreTypes, Font, Length, Utils, View } from '@nativescript/core';
import { colorProperty, fontInternalProperty, paddingBottomProperty, paddingLeftProperty, paddingRightProperty, paddingTopProperty } from '@nativescript/core/ui/styling/style-properties';
import { setWidgetCss, setWidgetScopedCss } from '@nativescript/core/ui/styling/gtk-style.linux';
import { connect } from '@nativescript/core/utils/gtk.linux';
import { blockSpacingProperty, codeBackgroundColorProperty, codeColorProperty, CommandValue, editableProperty, extensionsProperty, followEndProperty, hintProperty, linkColorProperty, MarkdownEditorBase, markdownEditorProperty, markdownProperty, MarkdownViewBase, mentionColorProperty, quoteBarColorProperty, scrollEnabledProperty, selectableProperty, spoilerColorProperty } from './common';
import { Native } from './native-module';
import { Block, MarkdownDocument, NativeComposer, OpsListener } from './desktop/ops';
import { BlockFlags, Command, ComposerMark, ContainerFlags, ContainerKind, Kind, Style, SYNTAX_DARK, SYNTAX_LIGHT } from './schema';

export * from './common';


const VERTICAL = 1;
const HORIZONTAL = 0;
const POLICY_AUTOMATIC = 1;
const POLICY_NEVER = 2;
const WRAP_WORD_CHAR = 2;
const TEXT_WRAP_WORD_CHAR = 3;
const ALIGN_START = 1;
const ROLE_HEADING = 19;
const PROP_LABEL = 4;
const PROP_LEVEL = 5;
const PANGO_ITALIC = 2;

const HEADING_SCALE = [175, 150, 125, 110, 100, 90];
const MENTION_URI = 'nsc-mention:';
const SPOILER_URI = 'nsc-spoiler:';

function tappable(c: { urls: string[]; runs: Int32Array }): boolean {
	if (c.urls.length) return true;
	for (let i = 2; i < c.runs.length; i += 4) if (c.runs[i] & Style.SPOILER) return true;
	return false;
}
const EDITOR_HEADING_SCALE = [1.5, 1.3, 1.15, 1.05, 1, 0.95];
const INDENT = 24;

function escape(s: string): string {
	let out = '';
	let at = 0;
	for (let i = 0; i < s.length; i++) {
		const c = s.charCodeAt(i);
		let r: string;
		if (c === 38) r = '&amp;';
		else if (c === 60) r = '&lt;';
		else if (c === 62) r = '&gt;';
		else if (c === 34) r = '&quot;';
		else continue;
		out += s.slice(at, i) + r;
		at = i + 1;
	}
	return at === 0 ? s : out + s.slice(at);
}

function css(c: Color | undefined): string | undefined {
	return c ? (c as any).linux : undefined;
}

function hex(c: Color | undefined): string | null {
	return c ? c.hex : null;
}

const OBJECT_REPLACEMENT = '\uFFFC';

/** Inline math at byte `index` of a label's text, where a placeholder reserves its space. */
interface InlineMath {
	index: number;
	tex: string;
	display: boolean;
}

function utf8Length(s: string, from: number, to: number): number {
	let n = 0;
	for (let i = from; i < to; i++) {
		const c = s.charCodeAt(i);
		if (c < 0x80) n += 1;
		else if (c < 0x800) n += 2;
		else if (c >= 0xd800 && c < 0xdc00 && i + 1 < to) {
			n += 4;
			i++;
		} else n += 3;
	}
	return n;
}

function address(widget: any): bigint {
	return (interop.handleof(widget) as any).toBigInt();
}

/** A math widget owned by JS until collected. */
function mathWidget(label?: any): any {
	return (interop as any).adopt(new interop.Pointer(label ? Native.gtkMath(address(label)) : Native.gtkMath()), g_object_unref);
}

function hasInlineMath(runs: Int32Array): boolean {
	for (let i = 2; i < runs.length; i += 4) if (runs[i] & (Style.MATH | Style.MATH_DISPLAY)) return true;
	return false;
}

interface Theme {
	code: string | null;
	footnote: string;
	spacing: number;
	/** Pango colors by syntax token. */
	syntax: string[];
	spoiler: string;
	mention: string | null;
}

interface Rec {
	root: any;
	/** The label (text kinds) or code label that can be updated in place. */
	label: any;
	/** Draws the label's inline math. */
	host: any;
	/** Table cells' math widgets. */
	cells?: any[];
	key: string;
	off: (() => void)[];
}

function headerKey(b: Block): string {
	return `${b.kind}:${b.level}:${b.flags}:${b.containers.join(',')}`;
}

/**
 * A GtkScrolledWindow over a vertical GtkBox with one widget per block. Text blocks are GtkLabels
 * with Pango markup, updated in place while a block grows, so a stream costs one markup set per frame.
 */
export class MarkdownView extends MarkdownViewBase {
	private _doc: MarkdownDocument;
	/** The native view; JS keeps every widget it creates so none is collected while shown. */
	private _sw: any;
	private _box: any;
	private _recs: Rec[] = [];
	private _scheduled = false;
	private _stick = true;
	private _off: (() => void)[] = [];
	private _revealed = new Set<string>();
	private _listener: OpsListener;
	private _theme: Theme;

	constructor() {
		super();
		this._doc = new MarkdownDocument(Native);
	}

	get document(): MarkdownDocument {
		return this._doc;
	}

	createNativeView(): any {
		const sw = gtk_scrolled_window_new();
		gtk_scrolled_window_set_policy(sw, POLICY_NEVER, POLICY_AUTOMATIC);
		const box = gtk_box_new(VERTICAL, 0);
		gtk_scrolled_window_set_child(sw, box);
		this._sw = sw;
		this._box = box;
		return sw;
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		const self = () => ref.deref();
		const appearance = () => self()?._rebuild();
		Application.on(Application.systemAppearanceChangedEvent, appearance);
		this._off.push(() => Application.off(Application.systemAppearanceChangedEvent, appearance));
		this._listener = {
			onReset: () => self()?._clearWidgets(),
			onInserted: (at, count) => {
				const v = self();
				if (!v) return;
				for (let i = 0; i < count; i++) v._insert(at + i, v._build(at + i));
			},
			onRemoved: (at, count) => {
				const v = self();
				if (!v) return;
				for (let i = 0; i < count; i++) v._remove(at);
			},
			onHeaderChanged: (at) => self()?._replace(at),
			onContent: (at) => self()?._replace(at),
		};
		const adj = gtk_scrolled_window_get_vadjustment(this.nativeViewProtected);
		const bottom = () => gtk_adjustment_get_upper(adj) - gtk_adjustment_get_page_size(adj);
		this._off.push(
			connect(adj, 'value-changed', () => {
				const v = self();
				if (v) v._stick = gtk_adjustment_get_value(adj) >= bottom() - 4;
			}),
			connect(adj, 'changed', () => {
				const v = self();
				if (v && v._stick && v.followEnd !== false && v.scrollEnabled !== false) gtk_adjustment_set_value(adj, bottom());
			}),
		);
		this._applyTheme();
		this._rebuild();
	}

	disposeNativeView(): void {
		for (const off of this._off) off();
		this._off = [];
		this._clearWidgets();
		this._sw = this._box = null;
		super.disposeNativeView();
	}

	append(chunk: string): void {
		this._doc.append(chunk);
		this._schedule();
	}

	finish(): void {
		this._doc.finish();
		this._schedule();
	}

	clear(): void {
		this._doc.clear();
		this._schedule();
	}

	setMarkdown(text: string, finished = true): void {
		this._doc.setText(text ?? '', finished);
		this._schedule();
	}

	private _schedule() {
		if (this._scheduled) return;
		this._scheduled = true;
		const run = () => {
			this._scheduled = false;
			this._flush();
		};
		if (typeof requestAnimationFrame === 'function') requestAnimationFrame(run);
		else setTimeout(run, 0);
	}

	_flush() {
		if (!this._box) return;
		if (this._doc.flush(this._listener) && this.scrollEnabled === false) this.requestLayout();
	}

	private _rebuild() {
		if (!this._box) return;
		this._theme = null;
		this._clearWidgets();
		const n = this._doc.blocks.length;
		for (let i = 0; i < n; i++) this._insert(i, this._build(i));
		this._schedule();
	}

	_clearWidgets() {
		for (const rec of this._recs) {
			for (const off of rec.off) off();
			if (this._box) gtk_box_remove(this._box, rec.root);
		}
		this._recs = [];
	}

	_insert(at: number, rec: Rec) {
		gtk_box_insert_child_after(this._box, rec.root, at > 0 ? this._recs[at - 1].root : null);
		this._recs.splice(at, 0, rec);
	}

	_remove(at: number) {
		const rec = this._recs[at];
		for (const off of rec.off) off();
		gtk_box_remove(this._box, rec.root);
		this._recs.splice(at, 1);
	}

	_replace(at: number) {
		const old = this._recs[at];
		const block = this._doc.blocks[at];
		if (old.label && old.key === headerKey(block) && block.content && this._update(old, block)) return;
		const rec = this._build(at);
		gtk_box_insert_child_after(this._box, rec.root, old.root);
		for (const off of old.off) off();
		gtk_box_remove(this._box, old.root);
		this._recs[at] = rec;
	}

	private get theme(): Theme {
		if (this._theme) return this._theme;
		this._theme = {
			code: hex(this.style.mdCodeColor),
			footnote: hex(this.style.mdLinkColor) ?? '#0a66c2',
			spacing: Length.toDevicePixels(this.style.mdBlockSpacing, 12) / Utils.layout.getDisplayDensity(),
			spoiler: hex(this.style.mdSpoilerColor) ?? '#8c959f',
			mention: hex(this.style.mdMentionColor),
			syntax: (Application.systemAppearance() === 'dark' ? SYNTAX_DARK : SYNTAX_LIGHT).map((v) => '#' + v.toString(16).padStart(6, '0')),
		};
		return this._theme;
	}

	private _applyTheme() {
		const s = this.style;
		const link = css(s.mdLinkColor) ?? '#0a66c2';
		const codeBg = css(s.mdCodeBackgroundColor) ?? 'alpha(currentColor, 0.08)';
		const bar = css(s.mdQuoteBarColor) ?? 'alpha(currentColor, 0.3)';
		const border = 'alpha(currentColor, 0.25)';
		const code = s.mdCodeColor ? `color: ${css(s.mdCodeColor)};` : '';
		setWidgetScopedCss(
			this.nativeViewProtected,
			'markdown',
			`& link { color: ${link}; }
& .md-code { background-color: ${codeBg}; border-radius: 6px; padding: 8px 12px 10px 12px; }
& .md-code.md-open { border-bottom-left-radius: 0; border-bottom-right-radius: 0; padding-bottom: 0; }
& .md-code.md-close { border-top-left-radius: 0; border-top-right-radius: 0; padding-top: 0; }
& .md-code.md-mid { border-radius: 0; padding-top: 0; padding-bottom: 0; }
& .md-mono { font-family: monospace; ${code} }
& .md-lang { opacity: 0.7; font-size: smaller; }
& .md-quote { border-left: 3px solid ${bar}; padding-left: 12px; }
& .md-table { border-top: 1px solid ${border}; border-left: 1px solid ${border}; }
& .md-cell { border-right: 1px solid ${border}; border-bottom: 1px solid ${border}; padding: 6px 10px; }
& .md-head { background-color: ${codeBg}; font-weight: 600; }`,
		);
	}

	_build(at: number): Rec {
		const block = this._doc.blocks[at];
		const t = this.theme;
		const rec: Rec = { root: null, label: null, host: null, key: headerKey(block), off: [] };
		let el: any;
		switch (block.kind) {
			case Kind.CODE:
				el = this._code(block, rec);
				break;
			case Kind.MATH:
				el = this._mathBlock(block, rec) ?? this._text(block, rec, t);
				break;
			case Kind.RULE:
				el = gtk_separator_new(HORIZONTAL);
				gtk_widget_set_margin_top(el, t.spacing / 2);
				break;
			case Kind.TABLE:
				el = this._table(block, rec, t);
				break;
			default:
				el = this._text(block, rec, t);
		}
		const root = this._containers(block, el);
		const open = block.kind === Kind.CODE && (block.flags & (BlockFlags.FIRST_CHUNK | BlockFlags.LAST_CHUNK)) !== 0 && (block.flags & BlockFlags.LAST_CHUNK) === 0;
		gtk_widget_set_margin_bottom(root, open ? 0 : block.kind === Kind.RULE ? t.spacing / 2 : t.spacing);
		rec.root = root;
		return rec;
	}

	/** `math` collects inline math, which then shows as a placeholder the label reserves space for. */
	private _markup(block: Block, from: number, to: number, t: Theme, math?: InlineMath[]): string {
		const c = block.content;
		const text = c.text;
		const runs = c.runs;
		const urls = c.urls;
		let out = '';
		let at = from;
		let bytes = 0;
		let counted = from;
		for (let i = 0; i < runs.length; i += 4) {
			const start = Math.max(runs[i], from);
			const end = Math.min(runs[i + 1], to);
			if (end <= start) continue;
			if (start > at) out += escape(text.slice(at, start));
			const style = runs[i + 2];
			if (math && style & (Style.MATH | Style.MATH_DISPLAY)) {
				const tex = text.slice(start, end);
				const display = (style & Style.MATH_DISPLAY) !== 0;
				if (Native.gtkMathOk(tex, display)) {
					bytes += utf8Length(text, counted, start);
					math.push({ index: bytes, tex, display });
					bytes += 3;
					counted = end;
					out += OBJECT_REPLACEMENT;
					at = end;
					continue;
				}
			}
			let attrs = '';
			if (style & Style.STRONG) attrs += ' weight="bold"';
			if (style & (Style.EMPHASIS | Style.MATH)) attrs += ' style="italic"';
			if (style & Style.STRIKE) attrs += ' strikethrough="true"';
			if (style & Style.UNDERLINE) attrs += ' underline="single"';
			if (style & Style.MARK) attrs += ' background="#ffd54f" bgalpha="45%"';
			if (style & (Style.CODE | Style.HTML)) {
				attrs += ' font_family="monospace" background="#808080" bgalpha="16%"';
				if (t.code) attrs += ` foreground="${t.code}"`;
			}
			if (style & (Style.SUPERSCRIPT | Style.FOOTNOTE_REF)) attrs += ' size="smaller" rise="4000"';
			else if (style & Style.SUBSCRIPT) attrs += ' size="smaller" rise="-2000"';
			if (style & Style.FOOTNOTE_REF) attrs += ` foreground="${t.footnote}"`;
			if (style & Style.TOKEN && runs[i + 3] > 0 && runs[i + 3] < t.syntax.length) attrs += ` foreground="${t.syntax[runs[i + 3]]}"`;
			const spoiler = style & Style.SPOILER ? this._hiddenSpoiler(block, runs, i) : undefined;
			if (spoiler !== undefined) attrs += ` foreground="${t.spoiler}" background="${t.spoiler}" underline="none"`;
			if (style & Style.MENTION) attrs += t.mention ? ` foreground="${t.mention}" underline="none"` : ' underline="none"';
			let inner = escape(text.slice(start, end));
			if (attrs) inner = `<span${attrs}>${inner}</span>`;
			const url =
				spoiler !== undefined
					? `${SPOILER_URI}${block.id}:${spoiler}`
					: style & Style.MENTION
						? MENTION_URI + encodeURIComponent(urls[runs[i + 3]])
						: style & Style.LINK
							? urls[runs[i + 3]]
							: undefined;
			out += url !== undefined ? `<a href="${escape(url)}">${inner}</a>` : inner;
			at = end;
		}
		if (to > at) out += escape(text.slice(at, to));
		return out;
	}

	private _blockMarkup(block: Block, t: Theme, math?: InlineMath[]): string {
		const c = block.content;
		let m = this._markup(block, 0, c.text.length, t, math);
		if (block.kind === Kind.HEADING) m = `<span size="${HEADING_SCALE[Math.min(Math.max(block.level, 1), 6) - 1]}%" weight="600">${m}</span>`;
		else if (block.kind === Kind.HTML) m = `<tt>${m}</tt>`;
		return m;
	}

	private _label(heading: boolean): any {
		const label = heading ? g_object_new(gtk_label_get_type(), 'accessible-role', ROLE_HEADING, null) : gtk_label_new(null);
		gtk_label_set_wrap(label, 1);
		gtk_label_set_wrap_mode(label, WRAP_WORD_CHAR);
		gtk_label_set_xalign(label, 0);
		gtk_label_set_selectable(label, this.selectable ? 1 : 0);
		return label;
	}

	private _links(label: any, rec: Rec) {
		const ref = new WeakRef(this);
		rec.off.push(
			connect(
				label,
				'activate-link',
				(_l: any, uri: any) => {
					const owner = ref.deref();
					return owner ? owner._activate(interop.stringFromCString(uri)) : false;
				},
				{ args: 1, returnsBool: true },
			),
		);
	}

	private _text(block: Block, rec: Rec, t: Theme): any {
		const label = this._label(block.kind === Kind.HEADING);
		if (block.kind === Kind.HEADING) gtk_accessible_update_property(label, PROP_LEVEL, Math.min(Math.max(block.level, 1), 6), -1);
		const c = block.content;
		if (!c) {
			gtk_widget_set_size_request(label, -1, Math.max(1, block.lines) * 20);
			return label;
		}
		const math = block.kind !== Kind.MATH && hasInlineMath(c.runs) ? [] : undefined;
		gtk_label_set_markup(label, this._blockMarkup(block, t, math));
		if (tappable(c)) this._links(label, rec);
		rec.label = label;
		if (!math) return label;
		rec.host = mathWidget(label);
		this._setInlineMath(rec.host, label, block, math, c.text);
		return rec.host;
	}

	private _setInlineMath(host: any, label: any, block: Block, math: InlineMath[], text: string) {
		const indexes = new Uint32Array(math.length);
		const texs: string[] = [];
		for (let i = 0; i < math.length; i++) {
			indexes[i] = math[i].display ? (math[i].index | Native.MATH_DISPLAY) >>> 0 : math[i].index;
			texs.push(math[i].tex);
		}
		const scale = block.kind === Kind.HEADING ? HEADING_SCALE[Math.min(Math.max(block.level, 1), 6) - 1] / 100 : 1;
		Native.gtkMathSet(address(host), this._mathColor(), this._fontSize() * scale, indexes, texs);
		gtk_accessible_update_property(label, PROP_LABEL, text, -1);
	}

	private _fontSize(): number {
		return this.style.fontSize > 0 ? this.style.fontSize : 15;
	}

	/** ARGB of the text color; 0 follows the widget's CSS color. */
	private _mathColor(): number {
		return this.style.color ? this.style.color.argb >>> 0 : 0;
	}


	/** Updates a block's label in place; false when it needs a new widget. */
	private _update(rec: Rec, block: Block): boolean {
		const t = this.theme;
		if (block.kind === Kind.CODE) {
			this._setCode(rec.label, block, t);
			return true;
		}
		if (block.kind === Kind.TABLE || block.kind === Kind.RULE || block.kind === Kind.MATH) return false;
		const math = hasInlineMath(block.content.runs) ? [] : undefined;
		if (!math !== !rec.host) return false;
		gtk_label_set_markup(rec.label, this._blockMarkup(block, t, math));
		if (math) this._setInlineMath(rec.host, rec.label, block, math, block.content.text);
		if (tappable(block.content) && rec.off.length === 0) this._links(rec.label, rec);
		return true;
	}

	/** Display math drawn natively; null when the TeX doesn't parse, which then shows as text. */
	private _mathBlock(block: Block, rec: Rec): any {
		const tex = block.content?.text;
		if (!tex || !Native.gtkMathOk(tex, true)) return null;
		const w = mathWidget();
		Native.gtkMathSet(address(w), this._mathColor(), this._fontSize() * 1.21, new Uint32Array([Native.MATH_DISPLAY]), [tex]);
		gtk_accessible_update_property(w, PROP_LABEL, tex, -1);
		rec.host = w;
		return w;
	}

	/** The start of the spoiler run `i` belongs to, if it is still hidden. */
	private _hiddenSpoiler(block: Block, runs: Int32Array, i: number): number | undefined {
		let first = i;
		while (first >= 4 && runs[first - 2] & Style.SPOILER && runs[first - 3] === runs[first]) first -= 4;
		const start = runs[first];
		return this._revealed.has(`${block.id}:${start}`) ? undefined : start;
	}

	/** Handles a label's link activation; true stops GTK from opening it. */
	_activate(uri: string): boolean {
		if (uri.startsWith(MENTION_URI)) {
			this._emitMentionTap(decodeURIComponent(uri.slice(MENTION_URI.length)));
			return true;
		}
		if (uri.startsWith(SPOILER_URI)) {
			const [id, start] = uri.slice(SPOILER_URI.length).split(':').map(Number);
			this._revealed.add(`${id}:${start}`);
			const at = this._doc.blocks.findIndex((b) => b.id === id);
			if (at >= 0) this._replace(at);
			return true;
		}
		return this._emitLinkTap(uri);
	}

	private _setCode(label: any, block: Block, t: Theme) {
		const text = block.content.text;
		const end = text.endsWith('\n') ? text.length - 1 : text.length;
		if (block.content.runs.length) gtk_label_set_markup(label, this._markup(block, 0, end, t));
		else gtk_label_set_text(label, text.slice(0, end));
	}

	private _code(block: Block, rec: Rec): any {
		const f = block.flags & (BlockFlags.FIRST_CHUNK | BlockFlags.LAST_CHUNK);
		const first = f === 0 || (block.flags & BlockFlags.FIRST_CHUNK) !== 0;
		const last = f === 0 || (block.flags & BlockFlags.LAST_CHUNK) !== 0;
		const box = gtk_box_new(VERTICAL, 0);
		gtk_widget_add_css_class(box, 'md-code');
		if (!last) gtk_widget_add_css_class(box, first ? 'md-open' : 'md-mid');
		else if (!first) gtk_widget_add_css_class(box, 'md-close');
		const lang = block.content?.lang ?? '';
		if (first) {
			const header = gtk_box_new(HORIZONTAL, 0);
			const label = gtk_label_new(lang);
			gtk_label_set_xalign(label, 0);
			gtk_widget_set_hexpand(label, 1);
			gtk_widget_add_css_class(label, 'md-lang');
			gtk_box_append(header, label);
			const copy = gtk_button_new_with_label('Copy');
			gtk_widget_add_css_class(copy, 'flat');
			gtk_accessible_update_property(copy, PROP_LABEL, lang ? `Copy ${lang} code` : 'Copy code', -1);
			const ref = new WeakRef(this);
			const id = block.id;
			rec.off.push(connect(copy, 'clicked', () => ref.deref()?._copyCode(id)));
			gtk_box_append(header, copy);
			gtk_widget_set_margin_bottom(header, 6);
			gtk_box_append(box, header);
		}
		const sw = gtk_scrolled_window_new();
		gtk_scrolled_window_set_policy(sw, POLICY_AUTOMATIC, POLICY_NEVER);
		gtk_scrolled_window_set_propagate_natural_height(sw, 1);
		const c = block.content;
		const label = gtk_label_new('');
		if (c) this._setCode(label, block, this.theme);
		gtk_label_set_xalign(label, 0);
		gtk_label_set_selectable(label, 1);
		gtk_widget_add_css_class(label, 'md-mono');
		if (!c) gtk_widget_set_size_request(label, -1, Math.max(1, block.lines) * 18);
		else rec.label = label;
		gtk_scrolled_window_set_child(sw, label);
		gtk_box_append(box, sw);
		gtk_accessible_update_property(box, PROP_LABEL, lang ? `code block, ${lang}` : 'code block', -1);
		return box;
	}

	/** The text of the whole code block `id` belongs to, across its chunks. */
	_copyCode(id: number) {
		const blocks = this._doc.blocks;
		let i = blocks.findIndex((b) => b.id === id);
		if (i < 0 || !this._box) return;
		let out = '';
		for (; i < blocks.length && blocks[i].kind === Kind.CODE; i++) {
			out += blocks[i].content?.text ?? '';
			const f = blocks[i].flags & (BlockFlags.FIRST_CHUNK | BlockFlags.LAST_CHUNK);
			if (f === 0 || blocks[i].flags & BlockFlags.LAST_CHUNK) break;
		}
		gdk_clipboard_set_text(gtk_widget_get_clipboard(this._box), out.endsWith('\n') ? out.slice(0, -1) : out);
	}

	private _table(block: Block, rec: Rec, t: Theme): any {
		const sw = gtk_scrolled_window_new();
		gtk_scrolled_window_set_policy(sw, POLICY_AUTOMATIC, POLICY_NEVER);
		gtk_scrolled_window_set_propagate_natural_height(sw, 1);
		const c = block.content;
		const table = c?.table;
		if (!c || !table) {
			gtk_widget_set_size_request(sw, -1, Math.max(1, block.lines) * 28);
			return sw;
		}
		const grid = gtk_grid_new();
		gtk_widget_add_css_class(grid, 'md-table');
		gtk_widget_set_halign(grid, ALIGN_START);
		const cells = table.cells;
		const hasMath = hasInlineMath(c.runs);
		for (let i = 0; i < cells.length; i += 4) {
			const row = cells[i];
			const col = cells[i + 1];
			const label = this._label(false);
			gtk_label_set_wrap(label, 0);
			const align = table.aligns[col];
			gtk_label_set_xalign(label, align === 2 ? 0.5 : align === 3 ? 1 : 0);
			gtk_widget_add_css_class(label, 'md-cell');
			if (row < table.headRows) gtk_widget_add_css_class(label, 'md-head');
			const math = hasMath ? [] : undefined;
			gtk_label_set_markup(label, this._markup(block, cells[i + 2], cells[i + 3], t, math));
			if (tappable(c)) this._links(label, rec);
			let cell = label;
			if (math?.length) {
				cell = mathWidget(label);
				this._setInlineMath(cell, label, block, math, c.text.slice(cells[i + 2], cells[i + 3]));
				(rec.cells ??= []).push(cell);
			}
			gtk_grid_attach(grid, cell, col, row, 1, 1);
		}
		gtk_scrolled_window_set_child(sw, grid);
		return sw;
	}

	/** Wraps `el` in quote bars and list markers, outermost container first. */
	private _containers(block: Block, el: any): any {
		const k = block.containers;
		let out = el;
		for (let i = k.length - 2; i >= 0; i -= 2) {
			const kind = k[i] & 0xff;
			const flags = (k[i] >> 8) & 0xff;
			const number = k[i + 1];
			if (kind === ContainerKind.QUOTE) {
				const box = gtk_box_new(VERTICAL, 0);
				gtk_widget_add_css_class(box, 'md-quote');
				gtk_box_append(box, out);
				out = box;
			} else if (kind === ContainerKind.LIST_ITEM) {
				const row = gtk_box_new(HORIZONTAL, 0);
				const marker = gtk_label_new(null);
				gtk_widget_set_size_request(marker, INDENT, -1);
				gtk_label_set_xalign(marker, 0);
				gtk_widget_set_valign(marker, ALIGN_START);
				if (flags & ContainerFlags.FIRST) {
					let text: string;
					let name: string;
					if (flags & ContainerFlags.TASK) {
						const checked = (flags & ContainerFlags.CHECKED) !== 0;
						text = checked ? '\u2611' : '\u2610';
						name = checked ? 'checked' : 'unchecked';
					} else if (flags & ContainerFlags.ORDERED) {
						text = name = `${number}.`;
					} else {
						text = '\u2022';
						name = 'bullet';
					}
					gtk_label_set_text(marker, text);
					gtk_accessible_update_property(marker, PROP_LABEL, name, -1);
				}
				gtk_box_append(row, marker);
				gtk_widget_set_hexpand(out, 1);
				gtk_box_append(row, out);
				out = row;
			} else {
				const box = gtk_box_new(VERTICAL, 0);
				gtk_widget_set_margin_start(box, INDENT);
				gtk_box_append(box, out);
				out = box;
			}
		}
		return out;
	}

	[markdownProperty.setNative](value: string) {
		this.setMarkdown(value ?? '', true);
	}

	[extensionsProperty.setNative](value: number) {
		const text = this.markdown ?? '';
		this._doc.dispose();
		this._doc = new MarkdownDocument(Native, value ?? -1, 0);
		this._clearWidgets();
		this._doc.setText(text, true);
		this._schedule();
	}

	[selectableProperty.setNative]() {
		this._rebuild();
	}

	[followEndProperty.setNative]() {}

	[scrollEnabledProperty.setNative](value: boolean) {
		const sw = this.nativeViewProtected;
		gtk_scrolled_window_set_policy(sw, POLICY_NEVER, value === false ? POLICY_NEVER : POLICY_AUTOMATIC);
		gtk_scrolled_window_set_propagate_natural_height(sw, value === false ? 1 : 0);
		this.requestLayout();
	}

	[colorProperty.setNative](value: Color) {
		setWidgetCss(this.nativeViewProtected, 'color', value instanceof Color ? `color:${css(value)};` : '');
	}

	[fontInternalProperty.setNative](value: Font) {
		setWidgetCss(this.nativeViewProtected, 'font', value instanceof Font ? (value as any).linuxCss : '');
	}

	[paddingTopProperty.setNative](value: CoreTypes.LengthType) {
		gtk_widget_set_margin_top(this._box, Length.toDevicePixels(value, 0) / Utils.layout.getDisplayDensity());
	}

	[paddingRightProperty.setNative](value: CoreTypes.LengthType) {
		gtk_widget_set_margin_end(this._box, Length.toDevicePixels(value, 0) / Utils.layout.getDisplayDensity());
	}

	[paddingBottomProperty.setNative](value: CoreTypes.LengthType) {
		gtk_widget_set_margin_bottom(this._box, Length.toDevicePixels(value, 0) / Utils.layout.getDisplayDensity());
	}

	[paddingLeftProperty.setNative](value: CoreTypes.LengthType) {
		gtk_widget_set_margin_start(this._box, Length.toDevicePixels(value, 0) / Utils.layout.getDisplayDensity());
	}

	[linkColorProperty.setNative]() {
		this._applyTheme();
		this._rebuild();
	}

	[codeColorProperty.setNative]() {
		this._applyTheme();
		this._rebuild();
	}

	[codeBackgroundColorProperty.setNative]() {
		this._applyTheme();
	}

	[quoteBarColorProperty.setNative]() {
		this._applyTheme();
	}

	[mentionColorProperty.setNative]() {
		this._rebuild();
	}

	[spoilerColorProperty.setNative]() {
		this._rebuild();
	}

	[blockSpacingProperty.setNative]() {
		this._rebuild();
	}
}

const SYNTAX = '#8c8c8c';
const LINK = '#0a66c2';
const QUOTE = '#6e6e6e';
const HTML = '#c2185b';
const CHECKED = '#2e7d32';

/**
 * A markdown source editor on a GtkTextView. Each change is diffed against the last text and sent to
 * the composer, and the composer's spans become GtkTextTags. Offsets are UTF-16 on our side and
 * characters on GTK's, so surrogate pairs are tracked to convert between them.
 */
export class MarkdownEditor extends MarkdownEditorBase {
	declare nativeViewProtected: any;
	private _composer: NativeComposer;
	private _overlay: any;
	private _sw: any;
	private _tv: any;
	private _buf: any;
	private _hint: any;
	private _text = '';
	private _spans = new Int32Array(0);
	private _spansLength = 0;
	/** UTF-16 indices of high surrogates in `_text`. */
	private _pairs: number[] = [];
	private _tags = new Map<number, any>();
	private _off: (() => void)[] = [];
	private _busy = false;
	private _running = false;
	private _lastStyle = -1;
	private _s: any;
	private _e: any;

	constructor() {
		super();
		this._composer = new Native.MarkdownComposer();
	}

	createNativeView(): any {
		const overlay = gtk_overlay_new();
		const sw = gtk_scrolled_window_new();
		gtk_scrolled_window_set_policy(sw, POLICY_NEVER, POLICY_AUTOMATIC);
		gtk_scrolled_window_set_propagate_natural_height(sw, 1);
		const tv = gtk_text_view_new();
		gtk_text_view_set_wrap_mode(tv, TEXT_WRAP_WORD_CHAR);
		gtk_scrolled_window_set_child(sw, tv);
		gtk_overlay_set_child(overlay, sw);
		const hint = gtk_label_new(null);
		gtk_widget_set_halign(hint, ALIGN_START);
		gtk_widget_set_valign(hint, ALIGN_START);
		gtk_widget_set_can_target(hint, 0);
		gtk_widget_add_css_class(hint, 'dim-label');
		gtk_widget_set_visible(hint, 0);
		gtk_overlay_add_overlay(overlay, hint);
		this._overlay = overlay;
		this._sw = sw;
		this._tv = tv;
		this._buf = gtk_text_view_get_buffer(tv);
		this._hint = hint;
		this._s = new _GtkTextIter();
		this._e = new _GtkTextIter();
		return overlay;
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		this._off.push(
			connect(this._buf, 'changed', () => ref.deref()?._onChanged()),
			connect(this._buf, 'mark-set', () => ref.deref()?._notifyStyle(), { args: 2 }),
		);
	}

	disposeNativeView(): void {
		for (const off of this._off) off();
		this._off = [];
		this._tags.clear();
		this._overlay = this._sw = this._tv = this._buf = this._hint = null;
		super.disposeNativeView();
	}

	get linux(): any {
		return this._tv;
	}

	onMeasure(widthMeasureSpec: number, heightMeasureSpec: number) {
		const { layout } = Utils;
		const width = layout.getMeasureSpecSize(widthMeasureSpec);
		const widthMode = layout.getMeasureSpecMode(widthMeasureSpec);
		const height = layout.getMeasureSpecSize(heightMeasureSpec);
		const heightMode = layout.getMeasureSpecMode(heightMeasureSpec);
		const size = this._tv ? layout.measureNativeView(this._tv, width, widthMode, height, heightMode) : { width: 0, height: 0 };
		const w = Math.min(Math.max(size.width, this.effectiveMinWidth), (this as any).effectiveMaxWidth);
		const h = Math.min(Math.max(size.height, this.effectiveMinHeight), (this as any).effectiveMaxHeight);
		this.setMeasuredDimension(View.resolveSizeAndState(w, width, widthMode, 0), View.resolveSizeAndState(h, height, heightMode, 0));
	}

	run(command: CommandValue, arg = 0, url?: string): boolean {
		const buf = this._buf;
		if (!buf) return false;
		gtk_text_buffer_get_selection_bounds(buf, this._s, this._e);
		const a = this._toUnits(gtk_text_iter_get_offset(this._s));
		const b = this._toUnits(gtk_text_iter_get_offset(this._e));
		const ed = this._composer.command(Math.min(a, b), Math.max(a, b), command, arg, url ?? '');
		if (!ed) return false;
		this._running = true;
		try {
			gtk_text_buffer_begin_user_action(buf);
			if (ed.end > ed.start) {
				gtk_text_buffer_get_iter_at_offset(buf, this._s, this._toChars(ed.start));
				gtk_text_buffer_get_iter_at_offset(buf, this._e, this._toChars(ed.end));
				gtk_text_buffer_delete(buf, this._s, this._e);
			}
			if (ed.text) {
				gtk_text_buffer_get_iter_at_offset(buf, this._s, this._toChars(ed.start));
				gtk_text_buffer_insert(buf, this._s, ed.text, -1);
			}
			gtk_text_buffer_end_user_action(buf);
		} finally {
			this._running = false;
		}
		gtk_text_buffer_get_iter_at_offset(buf, this._s, this._toChars(ed.selStart));
		gtk_text_buffer_get_iter_at_offset(buf, this._e, this._toChars(ed.selEnd));
		gtk_text_buffer_select_range(buf, this._s, this._e);
		this._notifyStyle();
		return true;
	}

	/** Style bits of the text at UTF-16 `offset`. */
	styleAt(offset: number): number {
		const s = this._spans;
		let lo = 0;
		let hi = s.length / 4 - 1;
		while (lo <= hi) {
			const mid = (lo + hi) >> 1;
			if (offset < s[mid * 4]) hi = mid - 1;
			else if (offset >= s[mid * 4 + 1]) lo = mid + 1;
			else return s[mid * 4 + 2];
		}
		return 0;
	}

	private _scanPairs() {
		const t = this._text;
		const pairs: number[] = [];
		for (let i = 0; i < t.length; i++) {
			const c = t.charCodeAt(i);
			if (c >= 0xd800 && c <= 0xdbff) pairs.push(i++);
		}
		this._pairs = pairs;
	}

	_toChars(units: number): number {
		const p = this._pairs;
		if (p.length === 0) return units;
		let lo = 0;
		let hi = p.length;
		while (lo < hi) {
			const mid = (lo + hi) >> 1;
			if (p[mid] < units - 1) lo = mid + 1;
			else hi = mid;
		}
		return units - lo;
	}

	_toUnits(chars: number): number {
		const p = this._pairs;
		if (p.length === 0) return chars;
		let lo = 0;
		let hi = p.length;
		while (lo < hi) {
			const mid = (lo + hi) >> 1;
			if (p[mid] - mid < chars) lo = mid + 1;
			else hi = mid;
		}
		return chars + lo;
	}

	private _read(): string {
		gtk_text_buffer_get_bounds(this._buf, this._s, this._e);
		const p = gtk_text_buffer_get_text(this._buf, this._s, this._e, 0);
		const text: string = interop.stringFromCString(p);
		g_free(p);
		return text ?? '';
	}

	private _setText(text: string) {
		const buf = this._buf;
		this._busy = true;
		try {
			gtk_text_buffer_begin_irreversible_action(buf);
			gtk_text_buffer_set_text(buf, text, -1);
			gtk_text_buffer_end_irreversible_action(buf);
		} finally {
			this._busy = false;
		}
		this._text = this._read();
		this._scanPairs();
		this._spans = new Int32Array(0);
		this._spansLength = 0;
		this._apply(this._composer.set(this._text));
		this._syncHint();
	}

	_onChanged() {
		if (this._busy || !this._buf) return;
		const next = this._read();
		const prev = this._text;
		if (next === prev) return;
		let start = 0;
		const max = Math.min(prev.length, next.length);
		while (start < max && prev.charCodeAt(start) === next.charCodeAt(start)) start++;
		let tail = 0;
		while (tail < max - start && prev.charCodeAt(prev.length - 1 - tail) === next.charCodeAt(next.length - 1 - tail)) tail++;
		const oldEnd = prev.length - tail;
		const inserted = next.slice(start, next.length - tail);
		this._text = next;
		this._scanPairs();
		const r = this._composer.edit(start, oldEnd, inserted, next.length);
		if (r) this._apply(r);
		else {
			this._spans = new Int32Array(0);
			this._spansLength = 0;
			this._apply(this._composer.set(next));
		}
		this._syncHint();
		this._emitMarkdown(next);
		if (!this._running && inserted === '\n' && oldEnd === start) {
			Promise.resolve().then(() => this.run(Command.NEWLINE));
		}
	}

	private _apply(r: Int32Array) {
		const count = r[0];
		const prefix = r[1];
		const suffix = r[2];
		const len = this._text.length;
		const lo = Math.min(r[3], len);
		const hi = Math.min(Math.max(r[4], lo), len);
		const mid = r.subarray(5);
		const buf = this._buf;
		if (hi > lo) {
			gtk_text_buffer_get_iter_at_offset(buf, this._s, this._toChars(lo));
			gtk_text_buffer_get_iter_at_offset(buf, this._e, this._toChars(hi));
			gtk_text_buffer_remove_all_tags(buf, this._s, this._e);
		}
		for (let i = 0; i < mid.length; i += 4) {
			const a = Math.min(mid[i], len);
			const b = Math.min(Math.max(mid[i + 1], a), len);
			const tag = b > a ? this._tagFor(mid[i + 2], mid[i + 3]) : null;
			if (!tag) continue;
			gtk_text_buffer_get_iter_at_offset(buf, this._s, this._toChars(a));
			gtk_text_buffer_get_iter_at_offset(buf, this._e, this._toChars(b));
			gtk_text_buffer_apply_tag(buf, tag, this._s, this._e);
		}
		const old = this._spans;
		const oldEnd = Math.max(old.length / 4 - suffix, prefix);
		const next = new Int32Array(count * 4);
		next.set(old.subarray(0, prefix * 4));
		next.set(mid, prefix * 4);
		const delta = len - this._spansLength;
		let o = prefix * 4 + mid.length;
		for (let i = oldEnd * 4; i < old.length; i += 4) {
			next[o++] = old[i] + delta;
			next[o++] = old[i + 1] + delta;
			next[o++] = old[i + 2];
			next[o++] = old[i + 3];
		}
		this._spans = next;
		this._spansLength = len;
	}

	/** One tag per style and heading level. Doubles go through g_object_set only as fractions, which the runtime passes as doubles. */
	private _tagFor(style: number, payload: number): any {
		const level = style & ComposerMark.HEADING ? payload & 0xf : 0;
		const key = (style << 4) | level;
		let tag = this._tags.get(key);
		if (tag !== undefined) return tag;
		tag = gtk_text_tag_new(null);
		if (style & (Style.STRONG | ComposerMark.HEADING)) g_object_set(tag, 'weight', 700, null);
		if (style & Style.EMPHASIS) g_object_set(tag, 'style', PANGO_ITALIC, null);
		if (style & Style.STRIKE && !(style & ComposerMark.SYNTAX)) g_object_set(tag, 'strikethrough', 1, null);
		const mono = (style & (Style.CODE | Style.MATH | Style.MATH_DISPLAY | ComposerMark.CODE_BLOCK)) !== 0;
		if (mono) {
			g_object_set(tag, 'family', 'monospace', null);
			g_object_set(tag, 'background', 'rgba(128,128,128,0.14)', null);
		}
		let scale = level > 0 ? EDITOR_HEADING_SCALE[Math.min(level, 6) - 1] : 1;
		if (style & (Style.SUPERSCRIPT | Style.SUBSCRIPT)) scale *= 0.85;
		if (scale !== 1 && !Number.isInteger(scale)) g_object_set(tag, 'scale', scale, null);
		let color: string | null = null;
		if (style & ComposerMark.CHECKED) color = CHECKED;
		else if (style & (ComposerMark.SYNTAX | ComposerMark.METADATA)) color = SYNTAX;
		else if (style & (Style.LINK | Style.FOOTNOTE_REF)) color = LINK;
		else if (style & Style.HTML) color = HTML;
		else if (style & ComposerMark.QUOTE) color = QUOTE;
		if (color) g_object_set(tag, 'foreground', color, null);
		gtk_text_tag_table_add(gtk_text_buffer_get_tag_table(this._buf), tag);
		this._tags.set(key, tag);
		return tag;
	}

	_notifyStyle() {
		const buf = this._buf;
		if (!buf) return;
		gtk_text_buffer_get_iter_at_mark(buf, this._s, gtk_text_buffer_get_insert(buf));
		const at = this._toUnits(gtk_text_iter_get_offset(this._s));
		const style = this.styleAt(at > 0 ? at - 1 : 0);
		if (style !== this._lastStyle) {
			this._lastStyle = style;
			this._emitStyle(style);
		}
	}

	private _syncHint() {
		if (this._hint) gtk_widget_set_visible(this._hint, this._text.length === 0 && !!this.hint ? 1 : 0);
	}

	[markdownEditorProperty.setNative](value: string) {
		if ((value ?? '') !== this._text) this._setText(value ?? '');
	}

	[hintProperty.setNative](value: string) {
		gtk_label_set_text(this._hint, value ?? '');
		this._syncHint();
	}

	[editableProperty.setNative](value: boolean) {
		gtk_text_view_set_editable(this._tv, value === false ? 0 : 1);
		gtk_text_view_set_cursor_visible(this._tv, value === false ? 0 : 1);
	}

	[colorProperty.setNative](value: Color) {
		setWidgetCss(this.nativeViewProtected, 'color', value instanceof Color ? `color:${css(value)};` : '');
	}

	[fontInternalProperty.setNative](value: Font) {
		setWidgetCss(this.nativeViewProtected, 'font', value instanceof Font ? (value as any).linuxCss : '');
	}
}
