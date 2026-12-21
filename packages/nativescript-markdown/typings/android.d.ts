declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module markdown {
					export class MarkdownView extends android.widget.FrameLayout {
						public static class: java.lang.Class<io.github.triniwiz.plugins.markdown.MarkdownView>;
						public constructor(context: android.content.Context);
						public constructor(context: android.content.Context, attrs: android.util.AttributeSet);
						public getTheme(): io.github.triniwiz.plugins.markdown.MarkdownTheme;
						public setTheme(theme: io.github.triniwiz.plugins.markdown.MarkdownTheme): void;
						public getThemeBuffer(): java.nio.ByteBuffer;
						public syncTheme(typeface: android.graphics.Typeface): void;
						public getFollowEnd(): boolean;
						public setFollowEnd(value: boolean): void;
						public getSelectable(): boolean;
						public setSelectable(value: boolean): void;
						public getScrollEnabled(): boolean;
						public setScrollEnabled(value: boolean): void;
						public getListener(): io.github.triniwiz.plugins.markdown.MarkdownView.Listener;
						public setListener(listener: io.github.triniwiz.plugins.markdown.MarkdownView.Listener): void;
						public configure(extensions: number, flags: number): void;
						public setMarkdown(text: string, finished: boolean): void;
						public append(chunk: string): void;
						public finish(): void;
						public clear(): void;
						public setContentPadding(left: number, top: number, right: number, bottom: number): void;
						public destroy(): void;
						public flushNow(): void;
					}
					export module MarkdownView {
						export class Listener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.markdown.MarkdownView.Listener>;
							public constructor(implementation: { onLinkTap(url: string): boolean; onMentionTap(handle: string): void });
							public constructor();
							public onLinkTap(url: string): boolean;
							public onMentionTap(handle: string): void;
						}
					}

					export class MarkdownTheme {
						public static class: java.lang.Class<io.github.triniwiz.plugins.markdown.MarkdownTheme>;
						public constructor();
						public constructor(context: android.content.Context);
						public constructor(codeBackground: number, markBackground: number, headingScale: androidNative.Array<number>);
						public getCodeBackground(): number;
						public setCodeBackground(value: number): void;
						public getMarkBackground(): number;
						public setMarkBackground(value: number): void;
						public getHeadingScale(): androidNative.Array<number>;
						public setHeadingScale(value: androidNative.Array<number>): void;
						public getTextSize(): number;
						public setTextSize(value: number): void;
						public getTextColor(): number;
						public setTextColor(value: number): void;
						public getLinkColor(): number;
						public setLinkColor(value: number): void;
						public getCodeTextColor(): number;
						public setCodeTextColor(value: number): void;
						public getQuoteBarColor(): number;
						public setQuoteBarColor(value: number): void;
						public getRuleColor(): number;
						public setRuleColor(value: number): void;
						public getTableBorderColor(): number;
						public setTableBorderColor(value: number): void;
						public getBlockSpacing(): number;
						public setBlockSpacing(value: number): void;
						public getIndent(): number;
						public setIndent(value: number): void;
						public getTypeface(): android.graphics.Typeface;
						public setTypeface(value: android.graphics.Typeface): void;
						public getMonoTypeface(): android.graphics.Typeface;
						public setMonoTypeface(value: android.graphics.Typeface): void;
					}

					export class MarkdownEditText extends android.widget.EditText {
						public static class: java.lang.Class<io.github.triniwiz.plugins.markdown.MarkdownEditText>;
						public constructor(context: android.content.Context);
						public constructor(context: android.content.Context, attrs: android.util.AttributeSet);
						public getComposer(): io.github.triniwiz.plugins.markdown.MarkdownComposer;
						public getTheme(): io.github.triniwiz.plugins.markdown.ComposerTheme;
						public setTheme(theme: io.github.triniwiz.plugins.markdown.ComposerTheme): void;
						public getEditable(): boolean;
						public setEditable(value: boolean): void;
						public getOnStyleChanged(): kotlin.jvm.functions.Function1<number, kotlin.Unit>;
						public setOnStyleChanged(callback: kotlin.jvm.functions.Function1<number, kotlin.Unit>): void;
						public getMarkdown(): string;
						public run(command: number): boolean;
						public run(command: number, arg: number): boolean;
						public run(command: number, arg: number, url: string): boolean;
						public styleAt(offset: number): number;
					}

					export class MarkdownComposer extends java.lang.Object implements java.lang.AutoCloseable {
						public static class: java.lang.Class<io.github.triniwiz.plugins.markdown.MarkdownComposer>;
						public constructor();
						public set(text: string): androidNative.Array<number>;
						public edit(start: number, oldEnd: number, inserted: string, full: string): androidNative.Array<number>;
						public command(selStart: number, selEnd: number, command: number, arg: number, url: string): io.github.triniwiz.plugins.markdown.ComposerEdit;
						public close(): void;
					}

					export class ComposerEdit {
						public static class: java.lang.Class<io.github.triniwiz.plugins.markdown.ComposerEdit>;
						public constructor(start: number, end: number, text: string, selStart: number, selEnd: number);
						public getStart(): number;
						public getEnd(): number;
						public getText(): string;
						public getSelStart(): number;
						public getSelEnd(): number;
					}

					export class ComposerTheme {
						public static class: java.lang.Class<io.github.triniwiz.plugins.markdown.ComposerTheme>;
						public constructor();
						public constructor(syntax: number, link: number, quote: number, html: number, checked: number, codeBackground: number, headingScale: androidNative.Array<number>);
						public getSyntax(): number;
						public getLink(): number;
						public getQuote(): number;
						public getHtml(): number;
						public getChecked(): number;
						public getCodeBackground(): number;
						public getHeadingScale(): androidNative.Array<number>;
					}
				}
			}
		}
	}
}

declare module kotlin {
	export class Unit {
		public static INSTANCE: kotlin.Unit;
	}
	export module jvm {
		export module functions {
			export class Function1<P1, R> {
				public constructor(implementation: { invoke(p1: P1): R });
				public invoke(p1: P1): R;
			}
		}
	}
}
