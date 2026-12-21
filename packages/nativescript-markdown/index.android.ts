import { Color, Font, Length } from '@nativescript/core';
import { colorProperty, fontInternalProperty, fontSizeProperty, paddingBottomProperty, paddingLeftProperty, paddingRightProperty, paddingTopProperty } from '@nativescript/core/ui/styling/style-properties';
import { blockSpacingProperty, codeBackgroundColorProperty, codeColorProperty, CommandValue, editableProperty, extensionsProperty, followEndProperty, hintProperty, linkColorProperty, markdownEditorProperty, MarkdownEditorBase, markdownProperty, MarkdownViewBase, mentionColorProperty, quoteBarColorProperty, scrollEnabledProperty, selectableProperty, spoilerColorProperty } from './common';

import { Layout } from './schema';

export * from './common';


const SP = 2;

export class MarkdownView extends MarkdownViewBase {
	declare nativeViewProtected: io.github.triniwiz.plugins.markdown.MarkdownView;
	private _themeQueued = false;
	/** Chunks that arrived before the native view existed. */
	private _pending: string[] = [];
	private _finished = false;
	private _theme: DataView;

	createNativeView() {
		return new io.github.triniwiz.plugins.markdown.MarkdownView(this._context);
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		this.nativeViewProtected.setListener(
			new io.github.triniwiz.plugins.markdown.MarkdownView.Listener({
				onLinkTap: (url: string) => ref.deref()?._emitLinkTap(url) ?? false,
				onMentionTap: (handle: string) => ref.deref()?._emitMentionTap(handle),
			}),
		);
		const view = this.nativeViewProtected;
		this._theme = new DataView((ArrayBuffer as any).from(view.getThemeBuffer()));
		for (const chunk of this._pending) view.append(chunk);
		this._pending = [];
		if (this._finished) view.finish();
	}

	disposeNativeView(): void {
		this.nativeViewProtected.setListener(null);
		this.nativeViewProtected.destroy();
		super.disposeNativeView();
	}

	append(chunk: string): void {
		if (this.nativeViewProtected) this.nativeViewProtected.append(chunk);
		else this._pending.push(chunk);
	}

	finish(): void {
		if (this.nativeViewProtected) this.nativeViewProtected.finish();
		else this._finished = true;
	}

	clear(): void {
		this._pending = [];
		this._finished = false;
		this.nativeViewProtected?.clear();
	}

	setMarkdown(text: string, finished = true): void {
		this._pending = [];
		if (this.nativeViewProtected) this.nativeViewProtected.setMarkdown(text ?? '', finished);
		else {
			this._pending.push(text ?? '');
			this._finished = finished;
		}
	}

	/** Theme fields change together, so property updates in one tick re-render once. */
	private _queueTheme() {
		if (this._themeQueued) return;
		this._themeQueued = true;
		Promise.resolve().then(() => {
			this._themeQueued = false;
			const view = this.nativeViewProtected;
			if (!view) return;
			const style = this.style;
			const t = this._theme;
			const T = Layout.theme;
			let set = 0;
			const color = (c: Color, at: number, bit: number) => {
				if (!c) return;
				t.setInt32(at, c.android, true);
				set |= bit;
			};
			if (style.fontSize > 0) {
				t.setFloat32(T.TEXT_SIZE, style.fontSize, true);
				set |= 1;
			}
			color(style.color, T.TEXT_COLOR, 2);
			color(style.mdLinkColor, T.LINK_COLOR, 4);
			color(style.mdCodeColor, T.CODE_TEXT_COLOR, 8);
			color(style.mdCodeBackgroundColor, T.CODE_BACKGROUND, 16);
			color(style.mdQuoteBarColor, T.QUOTE_BAR_COLOR, 32);
			if (style.mdBlockSpacing !== undefined) {
				t.setFloat32(T.BLOCK_SPACING, Length.toDevicePixels(style.mdBlockSpacing, 12), true);
				set |= 64;
			}
			color(style.mdMentionColor, T.MENTION_COLOR, 128);
			color(style.mdSpoilerColor, T.SPOILER_COLOR, 256);
			t.setUint32(T.SET, set, true);
			const font: Font = style.fontInternal;
			view.syncTheme(font && font !== Font.default ? font.getAndroidTypeface() : null);
		});
	}

	private _applyPadding() {
		const s = this.style;
		this.nativeViewProtected?.setContentPadding(Length.toDevicePixels(s.paddingLeft, 0), Length.toDevicePixels(s.paddingTop, 0), Length.toDevicePixels(s.paddingRight, 0), Length.toDevicePixels(s.paddingBottom, 0));
	}

	[markdownProperty.setNative](value: string) {
		this.nativeViewProtected.setMarkdown(value ?? '', true);
	}

	[extensionsProperty.setNative](value: number) {
		this.nativeViewProtected.configure(value ?? -1, 0);
		if (this.markdown) this.nativeViewProtected.setMarkdown(this.markdown, true);
	}

	[selectableProperty.setNative](value: boolean) {
		this.nativeViewProtected.setSelectable(!!value);
	}

	[followEndProperty.setNative](value: boolean) {
		this.nativeViewProtected.setFollowEnd(value !== false);
	}

	[scrollEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setScrollEnabled(value !== false);
	}

	[colorProperty.setNative]() {
		this._queueTheme();
	}

	[fontSizeProperty.setNative]() {
		this._queueTheme();
	}

	[fontInternalProperty.setNative]() {
		this._queueTheme();
	}

	[linkColorProperty.setNative]() {
		this._queueTheme();
	}

	[codeColorProperty.setNative]() {
		this._queueTheme();
	}

	[codeBackgroundColorProperty.setNative]() {
		this._queueTheme();
	}

	[quoteBarColorProperty.setNative]() {
		this._queueTheme();
	}

	[mentionColorProperty.setNative]() {
		this._queueTheme();
	}

	[spoilerColorProperty.setNative]() {
		this._queueTheme();
	}

	[blockSpacingProperty.setNative]() {
		this._queueTheme();
	}

	[paddingLeftProperty.setNative]() {
		this._applyPadding();
	}

	[paddingTopProperty.setNative]() {
		this._applyPadding();
	}

	[paddingRightProperty.setNative]() {
		this._applyPadding();
	}

	[paddingBottomProperty.setNative]() {
		this._applyPadding();
	}
}

export class MarkdownEditor extends MarkdownEditorBase {
	declare nativeViewProtected: io.github.triniwiz.plugins.markdown.MarkdownEditText;
	private _watcher: android.text.TextWatcher;

	createNativeView() {
		return new io.github.triniwiz.plugins.markdown.MarkdownEditText(this._context);
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		const view = this.nativeViewProtected;
		view.setOnStyleChanged(
			new kotlin.jvm.functions.Function1({
				invoke: (style: number) => {
					ref.deref()?._emitStyle(style);
					return kotlin.Unit.INSTANCE;
				},
			}),
		);
		this._watcher = new android.text.TextWatcher({
			beforeTextChanged() {},
			onTextChanged() {},
			afterTextChanged(e: android.text.Editable) {
				ref.deref()?._emitMarkdown(e.toString());
			},
		});
		view.addTextChangedListener(this._watcher);
	}

	disposeNativeView(): void {
		const view = this.nativeViewProtected;
		view.setOnStyleChanged(null);
		view.removeTextChangedListener(this._watcher);
		view.getComposer().close();
		super.disposeNativeView();
	}

	run(command: CommandValue, arg = 0, url?: string): boolean {
		return this.nativeViewProtected?.run(command, arg, url ?? null) ?? false;
	}

	[markdownEditorProperty.setNative](value: string) {
		const view = this.nativeViewProtected;
		if (view.getText().toString() !== (value ?? '')) view.setText(value ?? '');
	}

	[hintProperty.setNative](value: string) {
		this.nativeViewProtected.setHint(value ?? '');
	}

	private _applyPadding() {
		const s = this.style;
		this.nativeViewProtected?.setPadding(Length.toDevicePixels(s.paddingLeft, 0), Length.toDevicePixels(s.paddingTop, 0), Length.toDevicePixels(s.paddingRight, 0), Length.toDevicePixels(s.paddingBottom, 0));
	}

	[paddingLeftProperty.setNative]() {
		this._applyPadding();
	}

	[paddingTopProperty.setNative]() {
		this._applyPadding();
	}

	[paddingRightProperty.setNative]() {
		this._applyPadding();
	}

	[paddingBottomProperty.setNative]() {
		this._applyPadding();
	}

	[editableProperty.setNative](value: boolean) {
		this.nativeViewProtected.setEditable(value !== false);
	}

	[colorProperty.setNative](value: Color) {
		if (value) this.nativeViewProtected.setTextColor(value.android);
	}

	[fontSizeProperty.setNative](value: number) {
		if (value > 0) this.nativeViewProtected.setTextSize(SP, value);
	}

	[fontInternalProperty.setNative](value: Font) {
		if (value) this.nativeViewProtected.setTypeface(value.getAndroidTypeface());
	}
}
