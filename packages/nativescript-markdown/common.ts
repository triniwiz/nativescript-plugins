import { booleanConverter, Color, CoreTypes, CssProperty, EventData, Length, Property, Style, View } from '@nativescript/core';

import { Command } from './schema';

export { Command, ComposerMark, Extensions, Style as MarkdownStyle, SyntaxToken } from './schema';

export type CommandValue = (typeof Command)[keyof typeof Command];

export interface LinkTapEventData extends EventData {
	url: string;
	/** Set to true to stop the link from opening. */
	handled: boolean;
}

export interface MentionTapEventData extends EventData {
	/** The mention without its @. */
	handle: string;
}

export interface StyleChangeEventData extends EventData {
	/** `MarkdownStyle` and `ComposerMark` bits at the cursor. */
	style: number;
}

export interface MarkdownChangeEventData extends EventData {
	value: string;
}

export abstract class MarkdownViewBase extends View {
	static linkTapEvent = 'linkTap';
	static mentionTapEvent = 'mentionTap';

	declare markdown: string;
	declare extensions: number;
	declare selectable: boolean;
	declare followEnd: boolean;
	declare scrollEnabled: boolean;

	/** Appends a streamed chunk; layout happens once per frame however many chunks arrive. */
	abstract append(chunk: string): void;
	/** Marks the stream complete so open constructs (an unclosed fence, a half-written table) settle. */
	abstract finish(): void;
	abstract clear(): void;
	/** Replaces the content; `finished = false` keeps it open for further `append` calls. */
	abstract setMarkdown(text: string, finished?: boolean): void;

	get linkColor(): Color {
		return this.style.mdLinkColor;
	}
	set linkColor(value: Color) {
		this.style.mdLinkColor = value;
	}

	get codeColor(): Color {
		return this.style.mdCodeColor;
	}
	set codeColor(value: Color) {
		this.style.mdCodeColor = value;
	}

	get codeBackgroundColor(): Color {
		return this.style.mdCodeBackgroundColor;
	}
	set codeBackgroundColor(value: Color) {
		this.style.mdCodeBackgroundColor = value;
	}

	get quoteBarColor(): Color {
		return this.style.mdQuoteBarColor;
	}
	set quoteBarColor(value: Color) {
		this.style.mdQuoteBarColor = value;
	}

	get mentionColor(): Color {
		return this.style.mdMentionColor;
	}
	set mentionColor(value: Color) {
		this.style.mdMentionColor = value;
	}

	get spoilerColor(): Color {
		return this.style.mdSpoilerColor;
	}
	set spoilerColor(value: Color) {
		this.style.mdSpoilerColor = value;
	}

	get blockSpacing(): CoreTypes.LengthType {
		return this.style.mdBlockSpacing;
	}
	set blockSpacing(value: CoreTypes.LengthType) {
		this.style.mdBlockSpacing = value;
	}

	/** Returns true when a `linkTap` listener handled the link. */
	_emitLinkTap(url: string): boolean {
		if (!this.hasListeners(MarkdownViewBase.linkTapEvent)) {
			return false;
		}
		const args: LinkTapEventData = { eventName: MarkdownViewBase.linkTapEvent, object: this, url, handled: false };
		this.notify(args);
		return args.handled;
	}

	_emitMentionTap(handle: string) {
		const args: MentionTapEventData = { eventName: MarkdownViewBase.mentionTapEvent, object: this, handle };
		this.notify(args);
	}
}

declare module '@nativescript/core/ui/styling/style' {
	interface Style {
		mdLinkColor: Color;
		mdCodeColor: Color;
		mdCodeBackgroundColor: Color;
		mdQuoteBarColor: Color;
		mdMentionColor: Color;
		mdSpoilerColor: Color;
		mdBlockSpacing: CoreTypes.LengthType;
	}
}

export const markdownProperty = new Property<MarkdownViewBase, string>({ name: 'markdown', defaultValue: '' });
markdownProperty.register(MarkdownViewBase);

export const extensionsProperty = new Property<MarkdownViewBase, number>({
	name: 'extensions',
	defaultValue: -1,
	valueConverter: (v) => parseInt(v, 10),
});
extensionsProperty.register(MarkdownViewBase);

export const selectableProperty = new Property<MarkdownViewBase, boolean>({ name: 'selectable', defaultValue: false, valueConverter: booleanConverter });
selectableProperty.register(MarkdownViewBase);

export const followEndProperty = new Property<MarkdownViewBase, boolean>({ name: 'followEnd', defaultValue: true, valueConverter: booleanConverter });
followEndProperty.register(MarkdownViewBase);

export const scrollEnabledProperty = new Property<MarkdownViewBase, boolean>({ name: 'scrollEnabled', defaultValue: true, valueConverter: booleanConverter });
scrollEnabledProperty.register(MarkdownViewBase);

function colorProperty(name: string, cssName: string) {
	const p = new CssProperty<Style, Color>({
		name,
		cssName,
		equalityComparer: Color.equals,
		valueConverter: (v) => new Color(v),
	});
	p.register(Style);
	return p;
}

export const linkColorProperty = colorProperty('mdLinkColor', 'link-color');
export const codeColorProperty = colorProperty('mdCodeColor', 'code-color');
export const codeBackgroundColorProperty = colorProperty('mdCodeBackgroundColor', 'code-background-color');
export const quoteBarColorProperty = colorProperty('mdQuoteBarColor', 'quote-bar-color');
export const mentionColorProperty = colorProperty('mdMentionColor', 'mention-color');
export const spoilerColorProperty = colorProperty('mdSpoilerColor', 'spoiler-color');

export const blockSpacingProperty = new CssProperty<Style, CoreTypes.LengthType>({
	name: 'mdBlockSpacing',
	cssName: 'block-spacing',
	equalityComparer: Length.equals,
	valueConverter: Length.parse,
});
blockSpacingProperty.register(Style);

export abstract class MarkdownEditorBase extends View {
	static styleChangeEvent = 'styleChange';
	static markdownChangeEvent = 'markdownChange';

	declare markdown: string;
	declare hint: string;
	declare editable: boolean;

	/** Applies a `Command` at the selection; returns false when it doesn't apply there. */
	abstract run(command: CommandValue, arg?: number, url?: string): boolean;

	_emitStyle(style: number) {
		if (this.hasListeners(MarkdownEditorBase.styleChangeEvent)) {
			this.notify<StyleChangeEventData>({ eventName: MarkdownEditorBase.styleChangeEvent, object: this, style });
		}
	}

	_emitMarkdown(value: string) {
		markdownEditorProperty.nativeValueChange(this, value);
		if (this.hasListeners(MarkdownEditorBase.markdownChangeEvent)) {
			this.notify<MarkdownChangeEventData>({ eventName: MarkdownEditorBase.markdownChangeEvent, object: this, value });
		}
	}
}

export const markdownEditorProperty = new Property<MarkdownEditorBase, string>({ name: 'markdown', defaultValue: '' });
markdownEditorProperty.register(MarkdownEditorBase);

export const hintProperty = new Property<MarkdownEditorBase, string>({ name: 'hint', defaultValue: '' });
hintProperty.register(MarkdownEditorBase);

export const editableProperty = new Property<MarkdownEditorBase, boolean>({ name: 'editable', defaultValue: true, valueConverter: booleanConverter });
editableProperty.register(MarkdownEditorBase);
