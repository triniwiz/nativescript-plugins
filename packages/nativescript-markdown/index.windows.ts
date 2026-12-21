import { Application, Color, Length, Utils } from '@nativescript/core';
import { colorProperty, fontInternalProperty, fontSizeProperty } from '@nativescript/core/ui/styling/style-properties';
import { blockSpacingProperty, codeBackgroundColorProperty, codeColorProperty, CommandValue, editableProperty, extensionsProperty, followEndProperty, hintProperty, linkColorProperty, MarkdownEditorBase, markdownEditorProperty, markdownProperty, MarkdownViewBase, mentionColorProperty, quoteBarColorProperty, scrollEnabledProperty, selectableProperty, spoilerColorProperty } from './common';
import { Native } from './native-module';
import { mathPaths } from './desktop/math';
import { Block, MarkdownDocument, NativeComposer, OpsListener } from './desktop/ops';
import { BlockFlags, Command, ComposerMark, ContainerFlags, ContainerKind, Kind, Style, SYNTAX_DARK, SYNTAX_LIGHT } from './schema';
import { Xaml } from './winui';

export * from './common';


const HEADING_SCALE = [1.75, 1.5, 1.25, 1.1, 1, 0.9];
const INDENT = 24;
const MONO = 'Cascadia Mono, Consolas';

interface Theme {
	fontSize: number;
	fontFamily: any;
	foreground: any;
	link: any;
	code: any;
	codeBackground: any;
	quoteBar: any;
	rule: any;
	border: any;
	spacing: number;
	mono: any;
	/** `#AARRGGBB` of the text color when one is set. */
	foregroundHex: string | null;
	/** Brushes by syntax token, made on first use. */
	syntax: any[];
	dark: boolean;
	spoiler: any;
	mention: any;
}

function syntaxBrush(t: Theme, token: number): any {
	const palette = t.dark ? SYNTAX_DARK : SYNTAX_LIGHT;
	if (token <= 0 || token >= palette.length) return null;
	return (t.syntax[token] ??= brush(undefined, new Color(0xff000000 | palette[token])));
}

function brush(color: Color | undefined, fallback: Color): any {
	return new Xaml.Media.SolidColorBrush((color ?? fallback as any).windows);
}

/**
 * A ScrollViewer over a StackPanel with one element per block. Ops from the native document are
 * applied once per frame, so a fast stream costs one layout pass per frame.
 */
export class MarkdownView extends MarkdownViewBase {
	private _doc: MarkdownDocument;
	private _scroller: any;
	private _panel: any;
	private _theme: Theme;
	private _scheduled = false;
	private _delegates: any[] = [];
	private _offAppearance: (() => void) | null = null;
	private _revealed = new Set<string>();
	private _listener: OpsListener;

	constructor() {
		super();
		this._doc = new MarkdownDocument(Native);
	}

	get document(): MarkdownDocument {
		return this._doc;
	}

	createNativeView(): any {
		const { Controls } = Xaml;
		const panel = new Controls.StackPanel();
		this._panel = panel;
		const scroller = new Controls.ScrollViewer();
		scroller.HorizontalScrollBarVisibility = Controls.ScrollBarVisibility.Disabled;
		scroller.VerticalScrollBarVisibility = Controls.ScrollBarVisibility.Auto;
		scroller.Content = panel;
		this._scroller = scroller;
		return scroller;
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		const appearance = () => ref.deref()?._rebuild();
		Application.on(Application.systemAppearanceChangedEvent, appearance);
		this._offAppearance = () => Application.off(Application.systemAppearanceChangedEvent, appearance);
		const panel = () => ref.deref()?._panel;
		const build = (at: number) => ref.deref()?._build(at);
		this._listener = {
			onReset: () => panel()?.Children.Clear(),
			onInserted: (at, count) => {
				const p = panel();
				if (!p) return;
				const append = at === p.Children.Size;
				for (let i = 0; i < count; i++) {
					const el = build(at + i);
					if (append) p.Children.Append(el);
					else p.Children.InsertAt(at + i, el);
				}
			},
			onRemoved: (at, count) => {
				const p = panel();
				for (let i = 0; i < count; i++) p?.Children.RemoveAt(at);
			},
			onHeaderChanged: (at) => panel()?.Children.SetAt(at, build(at)),
			onContent: (at) => panel()?.Children.SetAt(at, build(at)),
		};
		this._rebuild();
	}

	disposeNativeView(): void {
		this._offAppearance?.();
		this._offAppearance = null;
		this._delegates = [];
		this._panel = null;
		this._scroller = null;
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

	private _flush() {
		if (!this._panel) return;
		const s = this._scroller;
		const pinned = this.followEnd !== false && this.scrollEnabled !== false && s.VerticalOffset >= s.ScrollableHeight - 4;
		if (this._doc.flush(this._listener) && pinned) {
			s.UpdateLayout();
			s.ChangeView(null, s.ScrollableHeight, null, true);
		}
	}

	private _rebuild() {
		if (!this._panel) return;
		this._theme = null;
		const children = this._panel.Children;
		children.Clear();
		const blocks = this._doc.blocks;
		for (let i = 0; i < blocks.length; i++) children.Append(this._build(i));
		this._schedule();
	}

	private get theme(): Theme {
		if (this._theme) return this._theme;
		const style = this.style;
		const fontSize = style.fontSize > 0 ? style.fontSize : 15;
		const font = style.fontInternal;
		this._theme = {
			fontSize,
			fontFamily: font?.fontFamily ? new Xaml.Media.FontFamily(font.fontFamily) : null,
			foreground: style.color ? brush(style.color, style.color) : null,
			foregroundHex: style.color ? style.color.hex : null,
			link: brush(style.mdLinkColor, new Color('#0A66C2')),
			code: style.mdCodeColor ? brush(style.mdCodeColor, style.mdCodeColor) : null,
			codeBackground: brush(style.mdCodeBackgroundColor, new Color(28, 127, 127, 127)),
			quoteBar: brush(style.mdQuoteBarColor, new Color(90, 127, 127, 127)),
			rule: brush(undefined, new Color(60, 127, 127, 127)),
			border: brush(undefined, new Color(70, 127, 127, 127)),
			spacing: Length.toDevicePixels(style.mdBlockSpacing, 12) / Utils.layout.getDisplayDensity(),
			mono: new Xaml.Media.FontFamily(MONO),
			syntax: [],
			dark: Application.systemAppearance() === 'dark',
			spoiler: brush(style.mdSpoilerColor, new Color('#8C959F')),
			mention: style.mdMentionColor ? brush(style.mdMentionColor, style.mdMentionColor) : null,
		};
		return this._theme;
	}

	private _build(at: number): any {
		const block = this._doc.blocks[at];
		const t = this.theme;
		let el: any;
		switch (block.kind) {
			case Kind.CODE:
				el = this._code(block, at, t);
				break;
			case Kind.RULE: {
				el = new Xaml.Controls.Border();
				el.Height = 1;
				el.Background = t.rule;
				el.Margin = Xaml.ThicknessHelper.FromLengths(0, t.spacing / 2, 0, t.spacing / 2);
				break;
			}
			case Kind.TABLE:
				el = this._table(block, t);
				break;
			default:
				el = this._text(block, t);
		}
		const chunked = block.kind === Kind.CODE && (block.flags & BlockFlags.LAST_CHUNK) === 0;
		if (block.kind !== Kind.RULE) el.Margin = Xaml.ThicknessHelper.FromLengths(0, 0, 0, chunked ? 0 : t.spacing);
		return this._containers(block, el, t);
	}

	private _text(block: Block, t: Theme): any {
		const rtb = new Xaml.Controls.RichTextBlock();
		rtb.IsTextSelectionEnabled = this.selectable === true;
		rtb.TextWrapping = Xaml.TextWrapping.Wrap;
		rtb.FontSize = t.fontSize;
		if (t.fontFamily) rtb.FontFamily = t.fontFamily;
		if (t.foreground) rtb.Foreground = t.foreground;
		const c = block.content;
		if (!c) {
			rtb.MinHeight = Math.max(1, block.lines) * t.fontSize * 1.4;
			return rtb;
		}
		const p = new Xaml.Documents.Paragraph();
		if (block.kind === Kind.HEADING) {
			p.FontSize = t.fontSize * HEADING_SCALE[Math.min(Math.max(block.level, 1), 6) - 1];
			p.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
			Xaml.Automation.AutomationProperties.SetHeadingLevel(rtb, Math.min(block.level, 9));
		} else if (block.kind === Kind.HTML) {
			p.FontFamily = t.mono;
		} else if (block.kind === Kind.MATH) {
			p.TextAlignment = Xaml.TextAlignment.Center;
		}
		this._inlines(p.Inlines, c.text, c.runs, 0, c.text.length, c.urls, t, block);
		rtb.Blocks.Append(p);
		return rtb;
	}

	private _inlines(inlines: any, text: string, runs: Int32Array, from: number, to: number, urls: string[], t: Theme, block?: Block) {
		let at = from;
		const plain = (end: number) => {
			if (end <= at) return;
			const r = new Xaml.Documents.Run();
			r.Text = text.slice(at, end);
			inlines.Append(r);
		};
		for (let i = 0; i < runs.length; i += 4) {
			const start = Math.max(runs[i], from);
			const end = Math.min(runs[i + 1], to);
			if (end <= start) continue;
			plain(start);
			const style = runs[i + 2];
			if (style & (Style.MATH | Style.MATH_DISPLAY)) {
				const display = (style & Style.MATH_DISPLAY) !== 0 || block?.kind === Kind.MATH;
				const tex = text.slice(start, end);
				const el = this._math(tex, display, t);
				if (el) {
					const box = new Xaml.Documents.InlineUIContainer();
					box.Child = el;
					inlines.Append(box);
					at = end;
					continue;
				}
			}
			const run = new Xaml.Documents.Run();
			run.Text = text.slice(start, end);
			if (style & Style.STRONG) run.FontWeight = Microsoft.UI.Text.FontWeights.Bold;
			if (style & (Style.EMPHASIS | Style.MATH)) run.FontStyle = Windows.UI.Text.FontStyle.Italic;
			const deco = (style & Style.UNDERLINE ? 1 : 0) | (style & Style.STRIKE ? 2 : 0);
			if (deco) run.TextDecorations = deco;
			if (style & Style.CODE) {
				run.FontFamily = t.mono;
				if (t.code) run.Foreground = t.code;
			}
			if (style & (Style.SUPERSCRIPT | Style.SUBSCRIPT | Style.FOOTNOTE_REF)) run.FontSize = t.fontSize * 0.75;
			if (style & Style.TOKEN) {
				const b = syntaxBrush(t, runs[i + 3]);
				if (b) run.Foreground = b;
			}
			const url = style & Style.LINK ? urls[runs[i + 3]] : undefined;
			const handle = style & Style.MENTION ? urls[runs[i + 3]] : undefined;
			const spoiler = style & Style.SPOILER && block ? this._hiddenSpoiler(block, runs, i) : undefined;
			if (spoiler !== undefined) {
				run.Text = '\u2588'.repeat(Math.min(end - start, 64));
				run.Foreground = t.spoiler;
				const link = new Xaml.Documents.Hyperlink();
				link.UnderlineStyle = 0;
				link.Inlines.Append(run);
				Xaml.Automation.AutomationProperties.SetName(link, 'spoiler');
				const ref = new WeakRef(this);
				const id = block.id;
				const d = NSWinRT.asDelegate('Windows.Foundation.TypedEventHandler`2<Microsoft.UI.Xaml.Documents.Hyperlink,Microsoft.UI.Xaml.Documents.HyperlinkClickEventArgs>', () => ref.deref()?._reveal(id, spoiler));
				this._delegates.push(d);
				link.Click = d;
				inlines.Append(link);
			} else if (handle !== undefined) {
				const link = new Xaml.Documents.Hyperlink();
				link.Foreground = t.mention ?? t.link;
				link.UnderlineStyle = 0;
				link.Inlines.Append(run);
				const ref = new WeakRef(this);
				const d = NSWinRT.asDelegate('Windows.Foundation.TypedEventHandler`2<Microsoft.UI.Xaml.Documents.Hyperlink,Microsoft.UI.Xaml.Documents.HyperlinkClickEventArgs>', () => ref.deref()?._emitMentionTap(handle));
				this._delegates.push(d);
				link.Click = d;
				inlines.Append(link);
			} else if (url !== undefined) {
				const link = new Xaml.Documents.Hyperlink();
				link.Foreground = t.link;
				link.Inlines.Append(run);
				const ref = new WeakRef(this);
				const d = NSWinRT.asDelegate('Windows.Foundation.TypedEventHandler`2<Microsoft.UI.Xaml.Documents.Hyperlink,Microsoft.UI.Xaml.Documents.HyperlinkClickEventArgs>', () => {
					const owner = ref.deref();
					if (owner && !owner._emitLinkTap(url)) Utils.openUrl(url);
				});
				this._delegates.push(d);
				link.Click = d;
				inlines.Append(link);
			} else {
				inlines.Append(run);
			}
			at = end;
		}
		plain(to);
	}

	/** Math drawn as XAML paths sitting on the text baseline; null when the TeX doesn't parse. */
	private _math(tex: string, display: boolean, t: Theme): any {
		const m = mathPaths(Native, tex, display, t.fontSize * (display ? 1.21 : 1));
		if (!m) return null;
		const fill = t.foregroundHex ? `"${t.foregroundHex}"` : '"{ThemeResource TextFillColorPrimaryBrush}"';
		let paths = '';
		for (const it of m.items) {
			const c = it.color ? `"#${(it.color >>> 0).toString(16).padStart(8, '0')}"` : fill;
			paths += it.stroke ? `<Path Data="${it.d}" Stroke=${c} StrokeThickness="${it.stroke}"/>` : `<Path Data="${it.d}" Fill=${c}/>`;
		}
		const xaml = `<Canvas xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Width="${Math.ceil(m.width)}" Height="${Math.ceil(m.height + m.depth)}">${paths}</Canvas>`;
		const canvas = Xaml.Markup.XamlReader.Load(xaml);
		const shift = new Xaml.Media.TranslateTransform();
		shift.Y = m.depth;
		canvas.RenderTransform = shift;
		Xaml.Automation.AutomationProperties.SetName(canvas, tex);
		return canvas;
	}

	/** The start of the spoiler run `i` belongs to, if it is still hidden. */
	private _hiddenSpoiler(block: Block, runs: Int32Array, i: number): number | undefined {
		let first = i;
		while (first >= 4 && runs[first - 2] & Style.SPOILER && runs[first - 3] === runs[first]) first -= 4;
		const start = runs[first];
		return this._revealed.has(`${block.id}:${start}`) ? undefined : start;
	}

	_reveal(id: number, start: number) {
		this._revealed.add(`${id}:${start}`);
		const at = this._doc.blocks.findIndex((b) => b.id === id);
		if (at >= 0 && this._panel) this._panel.Children.SetAt(at, this._build(at));
	}

	private _code(block: Block, at: number, t: Theme): any {
		const first = (block.flags & BlockFlags.FIRST_CHUNK) !== 0 || (block.flags & (BlockFlags.FIRST_CHUNK | BlockFlags.LAST_CHUNK)) === 0;
		const last = (block.flags & BlockFlags.LAST_CHUNK) !== 0 || (block.flags & (BlockFlags.FIRST_CHUNK | BlockFlags.LAST_CHUNK)) === 0;
		const { Controls } = Xaml;
		const border = new Controls.Border();
		border.Background = t.codeBackground;
		const r = 6;
		border.CornerRadius = Xaml.CornerRadiusHelper.FromRadii(first ? r : 0, first ? r : 0, last ? r : 0, last ? r : 0);
		border.Padding = Xaml.ThicknessHelper.FromLengths(12, first ? 8 : 0, 12, last ? 10 : 0);
		const stack = new Controls.StackPanel();
		const lang = block.content?.lang ?? '';
		if (first) {
			const header = new Controls.Grid();
			const label = new Controls.TextBlock();
			label.Text = lang;
			label.Opacity = 0.7;
			label.FontSize = t.fontSize * 0.8;
			label.VerticalAlignment = Xaml.VerticalAlignment.Center;
			header.Children.Append(label);
			const copy = new Controls.Button();
			copy.Content = 'Copy';
			copy.FontSize = t.fontSize * 0.8;
			copy.Padding = Xaml.ThicknessHelper.FromLengths(8, 2, 8, 2);
			copy.HorizontalAlignment = Xaml.HorizontalAlignment.Right;
			Xaml.Automation.AutomationProperties.SetName(copy, lang ? `Copy ${lang} code` : 'Copy code');
			const ref = new WeakRef(this);
			const id = block.id;
			const d = NSWinRT.asDelegate('Microsoft.UI.Xaml.RoutedEventHandler', () => ref.deref()?._copyCode(id));
			this._delegates.push(d);
			copy.Click = d;
			header.Children.Append(copy);
			header.Margin = Xaml.ThicknessHelper.FromLengths(0, 0, 0, 6);
			stack.Children.Append(header);
		}
		const scroller = new Controls.ScrollViewer();
		scroller.HorizontalScrollBarVisibility = Controls.ScrollBarVisibility.Auto;
		scroller.VerticalScrollBarVisibility = Controls.ScrollBarVisibility.Disabled;
		scroller.HorizontalScrollMode = Controls.ScrollMode.Auto;
		scroller.VerticalScrollMode = Controls.ScrollMode.Disabled;
		const text = new Controls.TextBlock();
		text.FontFamily = t.mono;
		text.FontSize = t.fontSize * 0.9;
		if (t.code ?? t.foreground) text.Foreground = t.code ?? t.foreground;
		text.IsTextSelectionEnabled = true;
		const c = block.content;
		if (c) {
			const end = c.text.endsWith('\n') ? c.text.length - 1 : c.text.length;
			if (c.runs.length) this._inlines(text.Inlines, c.text, c.runs, 0, end, c.urls, t);
			else text.Text = c.text.slice(0, end);
		} else text.MinHeight = Math.max(1, block.lines) * t.fontSize * 1.3;
		scroller.Content = text;
		stack.Children.Append(scroller);
		border.Child = stack;
		Xaml.Automation.AutomationProperties.SetName(border, lang ? `code block, ${lang}` : 'code block');
		return border;
	}

	/** The text of the whole code block `id` belongs to, across its chunks. */
	private _copyCode(id: number) {
		const blocks = this._doc.blocks;
		let i = blocks.findIndex((b) => b.id === id);
		if (i < 0) return;
		let out = '';
		for (; i < blocks.length && blocks[i].kind === Kind.CODE; i++) {
			out += blocks[i].content?.text ?? '';
			if (blocks[i].flags & BlockFlags.LAST_CHUNK || !(blocks[i].flags & BlockFlags.FIRST_CHUNK || blocks[i].flags & BlockFlags.LAST_CHUNK)) break;
		}
		Utils.copyToClipboard(out.endsWith('\n') ? out.slice(0, -1) : out);
	}

	private _table(block: Block, t: Theme): any {
		const { Controls } = Xaml;
		const scroller = new Controls.ScrollViewer();
		scroller.HorizontalScrollBarVisibility = Controls.ScrollBarVisibility.Auto;
		scroller.VerticalScrollBarVisibility = Controls.ScrollBarVisibility.Disabled;
		scroller.HorizontalScrollMode = Controls.ScrollMode.Auto;
		scroller.VerticalScrollMode = Controls.ScrollMode.Disabled;
		const c = block.content;
		const table = c?.table;
		if (!c || !table) {
			scroller.MinHeight = Math.max(1, block.lines) * t.fontSize * 1.8;
			return scroller;
		}
		const grid = new Controls.Grid();
		const cols = table.aligns.length;
		for (let i = 0; i < cols; i++) {
			const col = new Controls.ColumnDefinition();
			col.Width = Xaml.GridLengthHelper.Auto;
			grid.ColumnDefinitions.Append(col);
		}
		for (let i = 0; i < table.rows; i++) {
			const row = new Controls.RowDefinition();
			row.Height = Xaml.GridLengthHelper.Auto;
			grid.RowDefinitions.Append(row);
		}
		const cells = table.cells;
		for (let i = 0; i < cells.length; i += 4) {
			const row = cells[i];
			const col = cells[i + 1];
			const cell = new Controls.Border();
			cell.BorderBrush = t.border;
			cell.BorderThickness = Xaml.ThicknessHelper.FromLengths(col === 0 ? 1 : 0, row === 0 ? 1 : 0, 1, 1);
			cell.Padding = Xaml.ThicknessHelper.FromLengths(10, 6, 10, 6);
			const rtb = new Controls.RichTextBlock();
			rtb.FontSize = t.fontSize;
			rtb.IsTextSelectionEnabled = this.selectable === true;
			if (t.fontFamily) rtb.FontFamily = t.fontFamily;
			if (t.foreground) rtb.Foreground = t.foreground;
			const align = table.aligns[col];
			rtb.TextAlignment = align === 2 ? Xaml.TextAlignment.Center : align === 3 ? Xaml.TextAlignment.Right : Xaml.TextAlignment.Left;
			const p = new Xaml.Documents.Paragraph();
			if (row < table.headRows) {
				p.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
				cell.Background = t.codeBackground;
			}
			this._inlines(p.Inlines, c.text, c.runs, cells[i + 2], cells[i + 3], c.urls, t, block);
			rtb.Blocks.Append(p);
			cell.Child = rtb;
			Controls.Grid.SetRow(cell, row);
			Controls.Grid.SetColumn(cell, col);
			grid.Children.Append(cell);
		}
		scroller.Content = grid;
		return scroller;
	}

	/** Wraps `el` in quote bars and list markers, outermost container first. */
	private _containers(block: Block, el: any, t: Theme): any {
		const k = block.containers;
		if (k.length === 0) return el;
		const { Controls } = Xaml;
		let out = el;
		for (let i = k.length - 2; i >= 0; i -= 2) {
			const kind = k[i] & 0xff;
			const flags = (k[i] >> 8) & 0xff;
			const number = k[i + 1];
			const margin = out.Margin;
			if (kind === ContainerKind.QUOTE) {
				const bar = new Controls.Border();
				bar.BorderBrush = t.quoteBar;
				bar.BorderThickness = Xaml.ThicknessHelper.FromLengths(3, 0, 0, 0);
				bar.Padding = Xaml.ThicknessHelper.FromLengths(12, 0, 0, 0);
				out.Margin = Xaml.ThicknessHelper.FromLengths(0, 0, 0, 0);
				bar.Child = out;
				bar.Margin = margin;
				out = bar;
			} else if (kind === ContainerKind.LIST_ITEM) {
				const grid = new Controls.Grid();
				const markerCol = new Controls.ColumnDefinition();
				markerCol.Width = Xaml.GridLengthHelper.FromPixels(INDENT);
				const bodyCol = new Controls.ColumnDefinition();
				bodyCol.Width = Xaml.GridLengthHelper.FromValueAndType(1, Xaml.GridUnitType.Star);
				grid.ColumnDefinitions.Append(markerCol);
				grid.ColumnDefinitions.Append(bodyCol);
				if (flags & ContainerFlags.FIRST) {
					const marker = new Controls.TextBlock();
					marker.FontSize = t.fontSize;
					if (t.foreground) marker.Foreground = t.foreground;
					let label: string;
					if (flags & ContainerFlags.TASK) {
						const checked = (flags & ContainerFlags.CHECKED) !== 0;
						marker.Text = checked ? '\u2611' : '\u2610';
						label = checked ? 'checked' : 'unchecked';
					} else if (flags & ContainerFlags.ORDERED) {
						marker.Text = `${number}.`;
						label = `${number}.`;
					} else {
						marker.Text = '\u2022';
						label = 'bullet';
					}
					Xaml.Automation.AutomationProperties.SetName(marker, label);
					grid.Children.Append(marker);
				}
				Controls.Grid.SetColumn(out, 1);
				out.Margin = Xaml.ThicknessHelper.FromLengths(0, 0, 0, 0);
				grid.Children.Append(out);
				grid.Margin = margin;
				out = grid;
			} else {
				const pad = new Controls.Border();
				pad.Padding = Xaml.ThicknessHelper.FromLengths(INDENT, 0, 0, 0);
				out.Margin = Xaml.ThicknessHelper.FromLengths(0, 0, 0, 0);
				pad.Child = out;
				pad.Margin = margin;
				out = pad;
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
		this._panel?.Children.Clear();
		this._doc.setText(text, true);
		this._schedule();
	}

	[selectableProperty.setNative]() {
		this._rebuild();
	}

	[followEndProperty.setNative]() {}

	[scrollEnabledProperty.setNative](value: boolean) {
		const { Controls } = Xaml;
		this._scroller.VerticalScrollBarVisibility = value === false ? Controls.ScrollBarVisibility.Disabled : Controls.ScrollBarVisibility.Auto;
		this._scroller.VerticalScrollMode = value === false ? Controls.ScrollMode.Disabled : Controls.ScrollMode.Auto;
	}

	[colorProperty.setNative]() {
		this._rebuild();
	}

	[fontSizeProperty.setNative]() {
		this._rebuild();
	}

	[fontInternalProperty.setNative]() {
		this._rebuild();
	}

	[linkColorProperty.setNative]() {
		this._rebuild();
	}

	[codeColorProperty.setNative]() {
		this._rebuild();
	}

	[codeBackgroundColorProperty.setNative]() {
		this._rebuild();
	}

	[quoteBarColorProperty.setNative]() {
		this._rebuild();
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

const UNICODE_TEXT = 13;
const SYNTAX = new Color('#8C8C8C');
const QUOTE = new Color('#6E6E6E');
const HTML = new Color('#C2185B');
const CHECKED = new Color('#2E7D32');

/**
 * A markdown source editor on a RichEditBox. Each change is diffed against the last text and sent to
 * the composer; only characters whose highlight changed are reformatted, so typing inside plain text
 * leaves the undo stack alone.
 */
export class MarkdownEditor extends MarkdownEditorBase {
	declare nativeViewProtected: any;
	private _composer: NativeComposer;
	private _box: any;
	private _text = '';
	/** Applied format key per UTF-16 unit. */
	private _keys = new Int32Array(0);
	/** Highlight spans as start, end, style, payload. */
	private _spans = new Int32Array(0);
	private _formats = new Map<number, any>();
	private _delegates: any[] = [];
	private _busy = false;
	private _lastStyle = -1;
	private _spansLength = 0;

	constructor() {
		super();
		this._composer = new Native.MarkdownComposer();
	}

	createNativeView(): any {
		const box = new Xaml.Controls.RichEditBox();
		box.AcceptsReturn = true;
		box.TextWrapping = Xaml.TextWrapping.Wrap;
		box.IsSpellCheckEnabled = false;
		box.ClipboardCopyFormat = Xaml.Controls.RichEditClipboardFormat.PlainText;
		const off = Xaml.Controls.DisabledFormattingAccelerators;
		box.DisabledFormattingAccelerators = off.Bold | off.Italic | off.Underline;
		this._box = box;
		return box;
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		const box = this.nativeViewProtected;
		const changed = NSWinRT.asDelegate('Microsoft.UI.Xaml.RoutedEventHandler', () => ref.deref()?._onTextChanged());
		const selection = NSWinRT.asDelegate('Microsoft.UI.Xaml.RoutedEventHandler', () => ref.deref()?._notifyStyle());
		const paste = NSWinRT.asDelegate('Microsoft.UI.Xaml.Controls.TextControlPasteEventHandler', (_sender: any, e: any) => {
			e.Handled = true;
			box.Document.Selection.Paste(UNICODE_TEXT);
		});
		const loaded = NSWinRT.asDelegate('Microsoft.UI.Xaml.RoutedEventHandler', () => {
			const owner = ref.deref();
			if (!owner) return;
			owner._restyle();
			owner.nativeViewProtected?.Document.ClearUndoRedoHistory();
		});
		this._delegates = [changed, selection, paste, loaded];
		box.Loaded = loaded;
		box.TextChanged = changed;
		box.SelectionChanged = selection;
		box.Paste = paste;
		this._setText(this._text);
	}

	disposeNativeView(): void {
		this._delegates = [];
		this._formats.clear();
		this._box = null;
		super.disposeNativeView();
	}

	run(command: CommandValue, arg = 0, url?: string): boolean {
		const box = this.nativeViewProtected;
		if (!box) return false;
		const sel = box.Document.Selection;
		const ed = this._composer.command(sel.StartPosition, sel.EndPosition, command, arg, url ?? '');
		if (!ed) return false;
		box.Document.GetRange(ed.start, ed.end).Text = ed.text;
		this._onTextChanged();
		box.Document.Selection.SetRange(ed.selStart, ed.selEnd);
		this._notifyStyle();
		return true;
	}

	/** Style bits of the text at `offset`. */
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

	private _read(): string {
		const r = this.nativeViewProtected.Document.GetText(Microsoft.UI.Text.TextGetOptions.UseLf);
		const text: string = Array.isArray(r) ? r[r.length - 1] : r;
		return text ?? '';
	}

	private _setText(text: string) {
		const box = this.nativeViewProtected;
		this._busy = true;
		try {
			box.Document.SetText(Microsoft.UI.Text.TextSetOptions.None, text);
		} finally {
			this._busy = false;
		}
		this._text = this._read();
		this._keys = new Int32Array(this._text.length).fill(-1);
		this._spans = new Int32Array(0);
		this._spansLength = 0;
		this._apply(this._composer.set(this._text));
		box.Document.ClearUndoRedoHistory();
	}

	private _onTextChanged() {
		if (this._busy || !this.nativeViewProtected) return;
		const next = this._read();
		const prev = this._text;
		if (next === prev) return;
		let start = 0;
		const max = Math.min(prev.length, next.length);
		while (start < max && prev.charCodeAt(start) === next.charCodeAt(start)) start++;
		let tail = 0;
		while (tail < max - start && prev.charCodeAt(prev.length - 1 - tail) === next.charCodeAt(next.length - 1 - tail)) tail++;
		const oldEnd = prev.length - tail;
		const insEnd = next.length - tail;
		const inserted = next.slice(start, insEnd);
		this._text = next;
		const keys = new Int32Array(next.length);
		keys.set(this._keys.subarray(0, start));
		keys.fill(start > 0 ? this._keys[start - 1] : -1, start, insEnd);
		keys.set(this._keys.subarray(oldEnd), insEnd);
		this._keys = keys;
		const r = this._composer.edit(start, oldEnd, inserted, next.length);
		if (r) this._apply(r);
		else {
			this._spans = new Int32Array(0);
			this._spansLength = 0;
			this._apply(this._composer.set(next));
		}
		this._emitMarkdown(next);
		if (inserted === '\n' && oldEnd === start) {
			Promise.resolve().then(() => this.run(Command.NEWLINE));
		}
		this._notifyStyle();
	}

	private _apply(r: Int32Array) {
		const count = r[0];
		const prefix = r[1];
		const suffix = r[2];
		const len = this._text.length;
		const lo = Math.min(r[3], len);
		const hi = Math.min(Math.max(r[4], lo), len);
		const mid = r.subarray(5);
		const doc = this.nativeViewProtected.Document;
		doc.BatchDisplayUpdates();
		let at = lo;
		for (let i = 0; i <= mid.length; i += 4) {
			const end = i < mid.length ? Math.min(mid[i], len) : hi;
			if (end > at) this._format(doc, at, end, 0, 0);
			if (i === mid.length) break;
			const a = Math.min(Math.max(mid[i], lo), len);
			const b = Math.min(Math.max(mid[i + 1], a), len);
			if (b > a) this._format(doc, a, b, mid[i + 2], mid[i + 3]);
			at = Math.max(at, b);
		}
		doc.ApplyDisplayUpdates();
		const old = this._spans;
		const oldEnd = Math.max(old.length / 4 - suffix, prefix);
		const next = new Int32Array(count * 4);
		next.set(old.subarray(0, prefix * 4));
		next.set(mid, prefix * 4);
		const delta = len - this._spansLength;
		let o = (prefix * 4) + mid.length;
		for (let i = oldEnd * 4; i < old.length; i += 4) {
			next[o++] = old[i] + delta;
			next[o++] = old[i + 1] + delta;
			next[o++] = old[i + 2];
			next[o++] = old[i + 3];
		}
		this._spans = next;
		this._spansLength = len;
	}

	/** Formats only the runs inside `start..end` whose applied key differs. */
	private _format(doc: any, start: number, end: number, style: number, payload: number) {
		const level = style & ComposerMark.HEADING ? payload & 0xf : 0;
		const key = (style << 4) | level;
		const keys = this._keys;
		let i = start;
		while (i < end) {
			while (i < end && keys[i] === key) i++;
			if (i >= end) break;
			let j = i;
			while (j < end && keys[j] !== key) j++;
			const fmt = this._formatFor(doc, key, style, level);
			this._busy = true;
			try {
				doc.GetRange(i, j).CharacterFormat = fmt;
			} finally {
				this._busy = false;
			}
			keys.fill(key, i, j);
			i = j;
		}
	}

	private _formatFor(doc: any, key: number, style: number, level: number): any {
		let f = this._formats.get(key);
		if (f) return f;
		const On = Microsoft.UI.Text.FormatEffect.On;
		const Off = Microsoft.UI.Text.FormatEffect.Off;
		f = doc.GetDefaultCharacterFormat().GetClone();
		const size = this.style.fontSize > 0 ? this.style.fontSize : this.nativeViewProtected.FontSize;
		const mono = (style & (Style.CODE | Style.MATH | Style.MATH_DISPLAY | ComposerMark.CODE_BLOCK)) !== 0;
		let scaled = level > 0 ? size * HEADING_SCALE[Math.min(level, 6) - 1] : size;
		if (style & (Style.SUPERSCRIPT | Style.SUBSCRIPT)) scaled *= 0.85;
		f.Size = scaled;
		if (mono) f.Name = 'Cascadia Mono';
		else if (this.style.fontInternal?.fontFamily) f.Name = this.style.fontInternal.fontFamily;
		f.Bold = style & (Style.STRONG | ComposerMark.HEADING) ? On : Off;
		f.Italic = style & Style.EMPHASIS ? On : Off;
		f.Strikethrough = style & Style.STRIKE && !(style & ComposerMark.SYNTAX) ? On : Off;
		let color: Color = this.style.color;
		if (style & ComposerMark.CHECKED) color = CHECKED;
		else if (style & (ComposerMark.SYNTAX | ComposerMark.METADATA)) color = SYNTAX;
		else if (style & (Style.LINK | Style.FOOTNOTE_REF)) color = new Color('#0A66C2');
		else if (style & Style.HTML) color = HTML;
		else if (style & ComposerMark.QUOTE) color = QUOTE;
		if (color) f.ForegroundColor = (color as any).windows;
		this._formats.set(key, f);
		return f;
	}

	_restyle() {
		this._formats.clear();
		if (!this.nativeViewProtected) return;
		this._keys.fill(-1);
		this._spans = new Int32Array(0);
		this._spansLength = 0;
		this._apply(this._composer.set(this._text));
	}

	_notifyStyle() {
		const box = this.nativeViewProtected;
		if (!box) return;
		const at = box.Document.Selection.StartPosition;
		const style = this.styleAt(at > 0 ? at - 1 : 0);
		if (style !== this._lastStyle) {
			this._lastStyle = style;
			this._emitStyle(style);
		}
	}

	[markdownEditorProperty.setNative](value: string) {
		if ((value ?? '') !== this._text) this._setText(value ?? '');
	}

	[hintProperty.setNative](value: string) {
		this.nativeViewProtected.PlaceholderText = value ?? '';
	}

	[editableProperty.setNative](value: boolean) {
		this.nativeViewProtected.IsReadOnly = value === false;
	}

	[colorProperty.setNative](value: Color) {
		if (value) this.nativeViewProtected.Foreground = new Xaml.Media.SolidColorBrush((value as any).windows);
		this._restyle();
	}

	[fontSizeProperty.setNative](value: number) {
		if (value > 0) this.nativeViewProtected.FontSize = value;
		this._restyle();
	}

	[fontInternalProperty.setNative]() {
		this._restyle();
	}
}
