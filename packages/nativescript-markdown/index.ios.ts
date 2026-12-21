import { Color, Font, Length } from '@nativescript/core';
import { colorProperty, fontInternalProperty, fontSizeProperty, paddingBottomProperty, paddingLeftProperty, paddingRightProperty, paddingTopProperty } from '@nativescript/core/ui/styling/style-properties';
import { blockSpacingProperty, codeBackgroundColorProperty, codeColorProperty, CommandValue, editableProperty, extensionsProperty, followEndProperty, hintProperty, linkColorProperty, markdownEditorProperty, MarkdownEditorBase, markdownProperty, MarkdownViewBase, mentionColorProperty, quoteBarColorProperty, scrollEnabledProperty, selectableProperty, spoilerColorProperty } from './common';

export * from './common';


function dip(value: any, fallback: number): number {
	return Length.toDevicePixels(value, fallback) / UIScreen.mainScreen.scale;
}

export class MarkdownView extends MarkdownViewBase {
	declare nativeViewProtected: NSCMarkdownView;

	createNativeView() {
		return NSCMarkdownView.alloc().initWithFrame(CGRectZero);
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		this.nativeViewProtected.onLinkTap = (url: string) => ref.deref()?._emitLinkTap(url) ?? false;
		this.nativeViewProtected.onMentionTap = (handle: string) => ref.deref()?._emitMentionTap(handle);
	}

	disposeNativeView(): void {
		this.nativeViewProtected.onLinkTap = null;
		this.nativeViewProtected.onMentionTap = null;
		super.disposeNativeView();
	}

	/** With scrolling off the view is as tall as its content. */
	onMeasure(widthMeasureSpec: number, heightMeasureSpec: number): void {
		const view = this.nativeViewProtected;
		if (!view || this.scrollEnabled !== false) {
			super.onMeasure(widthMeasureSpec, heightMeasureSpec);
			return;
		}
		const scale = UIScreen.mainScreen.scale;
		const width = (widthMeasureSpec >> 0) & 0x3fffffff;
		view.flushNow();
		const size = view.sizeThatFits(CGSizeMake(width / scale, Number.MAX_VALUE));
		this.setMeasuredDimension(width, Math.ceil(size.height * scale));
	}

	append(chunk: string): void {
		this.nativeViewProtected?.append(chunk);
		if (this.scrollEnabled === false) this.requestLayout();
	}

	finish(): void {
		this.nativeViewProtected?.finish();
	}

	clear(): void {
		this.nativeViewProtected?.clear();
	}

	setMarkdown(text: string, finished = true): void {
		this.nativeViewProtected?.setMarkdownFinished(text ?? '', finished);
		if (this.scrollEnabled === false) this.requestLayout();
	}

	private _applyPadding() {
		const s = this.style;
		this.nativeViewProtected.contentInset = new UIEdgeInsets({ top: dip(s.paddingTop, 0), left: dip(s.paddingLeft, 0), bottom: dip(s.paddingBottom, 0), right: dip(s.paddingRight, 0) });
	}

	[markdownProperty.setNative](value: string) {
		this.setMarkdown(value ?? '', true);
	}

	[extensionsProperty.setNative](value: number) {
		this.nativeViewProtected.configure(value ?? -1, 0);
		if (this.markdown) this.setMarkdown(this.markdown, true);
	}

	[selectableProperty.setNative](value: boolean) {
		this.nativeViewProtected.selectable = !!value;
	}

	[followEndProperty.setNative](value: boolean) {
		this.nativeViewProtected.followEnd = value !== false;
	}

	[scrollEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.scrollEnabled = value !== false;
		this.requestLayout();
	}

	[colorProperty.setNative](value: Color) {
		this.nativeViewProtected.theme.textColor = value ? value.ios : UIColor.labelColor;
	}

	[fontSizeProperty.setNative]() {
		this._applyFont();
	}

	[fontInternalProperty.setNative]() {
		this._applyFont();
	}

	private _applyFont() {
		const theme = this.nativeViewProtected.theme;
		const size = this.style.fontSize > 0 ? this.style.fontSize : 17;
		const font: Font = this.style.fontInternal;
		theme.font = font ? font.getUIFont(UIFont.systemFontOfSize(size)).fontWithSize(size) : UIFont.systemFontOfSize(size);
	}

	[linkColorProperty.setNative](value: Color) {
		this.nativeViewProtected.theme.linkColor = value ? value.ios : UIColor.linkColor;
	}

	[codeColorProperty.setNative](value: Color) {
		this.nativeViewProtected.theme.codeTextColor = value ? value.ios : null;
	}

	[codeBackgroundColorProperty.setNative](value: Color) {
		if (value) this.nativeViewProtected.theme.codeBackground = value.ios;
	}

	[quoteBarColorProperty.setNative](value: Color) {
		if (value) this.nativeViewProtected.theme.quoteBarColor = value.ios;
	}

	[mentionColorProperty.setNative](value: Color) {
		this.nativeViewProtected.theme.mentionColor = value ? value.ios : null;
	}

	[spoilerColorProperty.setNative](value: Color) {
		if (value) this.nativeViewProtected.theme.spoilerColor = value.ios;
	}

	[blockSpacingProperty.setNative](value: any) {
		this.nativeViewProtected.theme.blockSpacing = dip(value, 12 * UIScreen.mainScreen.scale);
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
	declare nativeViewProtected: NSCMarkdownTextView;
	private _observer: any;
	private _hint: UILabel;
	private _hintEdges: NSLayoutConstraint[];

	createNativeView() {
		const view = NSCMarkdownTextView.alloc().initWithFrameTextContainer(CGRectZero, null);
		view.backgroundColor = UIColor.clearColor;
		return view;
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		const view = this.nativeViewProtected;
		view.onStyleChanged = (style: number) => ref.deref()?._emitStyle(style);
		this._observer = NSNotificationCenter.defaultCenter.addObserverForNameObjectQueueUsingBlock(UITextViewTextDidChangeNotification, view, null, () => {
			const owner = ref.deref();
			if (!owner) return;
			owner._syncHint();
			owner._emitMarkdown(owner.nativeViewProtected.markdown);
		});
	}

	disposeNativeView(): void {
		this.nativeViewProtected.onStyleChanged = null;
		if (this._observer) NSNotificationCenter.defaultCenter.removeObserver(this._observer);
		this._observer = null;
		super.disposeNativeView();
	}

	run(command: CommandValue, arg = 0, url?: string): boolean {
		const view = this.nativeViewProtected;
		if (!view) return false;
		const ok = view.runArgUrl(command, arg, url ?? '');
		if (ok) {
			this._syncHint();
			this._emitMarkdown(view.markdown);
		}
		return ok;
	}

	_syncHint() {
		if (this._hint) this._hint.hidden = this.nativeViewProtected.markdown.length > 0;
	}

	[markdownEditorProperty.setNative](value: string) {
		const view = this.nativeViewProtected;
		if (view.markdown !== (value ?? '')) view.markdown = value ?? '';
		this._syncHint();
	}

	[hintProperty.setNative](value: string) {
		const view = this.nativeViewProtected;
		if (!value) {
			this._hint?.removeFromSuperview();
			this._hint = null;
			return;
		}
		if (!this._hint) {
			const label = UILabel.new();
			label.textColor = UIColor.placeholderTextColor;
			label.numberOfLines = 0;
			label.translatesAutoresizingMaskIntoConstraints = false;
			view.addSubview(label);
			this._hintEdges = [label.topAnchor.constraintEqualToAnchor(view.topAnchor), label.leadingAnchor.constraintEqualToAnchor(view.leadingAnchor), label.widthAnchor.constraintLessThanOrEqualToAnchor(view.widthAnchor)];
			NSLayoutConstraint.activateConstraints(this._hintEdges as any);
			this._hint = label;
			this._layoutHint();
		}
		this._hint.font = view.font ?? UIFont.preferredFontForTextStyle(UIFontTextStyleBody);
		this._hint.text = value;
		this._syncHint();
	}

	private _layoutHint() {
		if (!this._hint) return;
		const view = this.nativeViewProtected;
		const inset = view.textContainerInset;
		const pad = view.textContainer.lineFragmentPadding;
		const [top, leading, width] = this._hintEdges;
		top.constant = inset.top;
		leading.constant = inset.left + pad;
		width.constant = -(inset.left + inset.right + pad * 2);
	}

	private _applyPadding() {
		const s = this.style;
		const edge = (value: any, fallback: number) => (value == null ? fallback : dip(value, 0));
		this.nativeViewProtected.textContainerInset = new UIEdgeInsets({ top: edge(s.paddingTop, 8), left: edge(s.paddingLeft, 0), bottom: edge(s.paddingBottom, 8), right: edge(s.paddingRight, 0) });
		this._layoutHint();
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
		this.nativeViewProtected.editable = value !== false;
	}

	[colorProperty.setNative](value: Color) {
		const view = this.nativeViewProtected;
		view.theme.textColor = value ? value.ios : UIColor.labelColor;
		view.theme = view.theme;
	}

	[fontSizeProperty.setNative]() {
		this._applyFont();
	}

	[fontInternalProperty.setNative]() {
		this._applyFont();
	}

	private _applyFont() {
		const size = this.style.fontSize > 0 ? this.style.fontSize : UIFont.preferredFontForTextStyle(UIFontTextStyleBody).pointSize;
		const font: Font = this.style.fontInternal;
		const ui = font ? font.getUIFont(UIFont.systemFontOfSize(size)).fontWithSize(size) : UIFont.systemFontOfSize(size);
		const view = this.nativeViewProtected;
		view.theme.font = ui;
		view.theme = view.theme;
		if (this._hint) this._hint.font = ui;
	}
}
