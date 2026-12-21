import { Color, CoreTypes, EventData } from '@nativescript/core';
import { CommandValue, MarkdownEditorBase, MarkdownViewBase } from './common';

export { Command, CommandValue, ComposerMark, Extensions, LinkTapEventData, MarkdownChangeEventData, MarkdownStyle, MentionTapEventData, StyleChangeEventData, SyntaxToken } from './common';

/**
 * Renders markdown, including streams that grow a few characters at a time. Chunks passed to
 * `append` are parsed natively and laid out at most once per frame; only blocks near the screen
 * hold their text.
 *
 * CSS: `color`, `font-size`, `font-family`, `link-color`, `code-color`, `code-background-color`,
 * `quote-bar-color`, `mention-color`, `spoiler-color`, `block-spacing`.
 */
export class MarkdownView extends MarkdownViewBase {
	static linkTapEvent: string;
	/** A tapped `@handle`, with `Extensions.MENTIONS` on. */
	static mentionTapEvent: string;

	/** The whole content; setting it replaces what `append` built. */
	markdown: string;
	/** `Extensions` bits; -1 (the default) is `Extensions.DEFAULT`. */
	extensions: number;
	selectable: boolean;
	/** While streaming, keep the end in view if the user hasn't scrolled away from it. Default true. */
	followEnd: boolean;
	/** False sizes the view to its content, for a message inside an app's own list. Default true. */
	scrollEnabled: boolean;

	linkColor: Color;
	codeColor: Color;
	codeBackgroundColor: Color;
	quoteBarColor: Color;
	/** Defaults to the link color. */
	mentionColor: Color;
	spoilerColor: Color;
	blockSpacing: CoreTypes.LengthType;

	append(chunk: string): void;
	finish(): void;
	clear(): void;
	setMarkdown(text: string, finished?: boolean): void;

	on(event: 'linkTap', callback: (args: import('./common').LinkTapEventData) => void, thisArg?: any): void;
	on(event: 'mentionTap', callback: (args: import('./common').MentionTapEventData) => void, thisArg?: any): void;
	on(event: string, callback: (args: EventData) => void, thisArg?: any): void;
}

/**
 * A markdown source editor: syntax is styled as it is typed, lists and quotes continue on Enter,
 * and `run` applies toolbar commands at the selection.
 */
export class MarkdownEditor extends MarkdownEditorBase {
	static styleChangeEvent: string;
	static markdownChangeEvent: string;

	markdown: string;
	hint: string;
	editable: boolean;

	run(command: CommandValue, arg?: number, url?: string): boolean;

	on(event: 'styleChange', callback: (args: import('./common').StyleChangeEventData) => void, thisArg?: any): void;
	on(event: 'markdownChange', callback: (args: import('./common').MarkdownChangeEventData) => void, thisArg?: any): void;
	on(event: string, callback: (args: EventData) => void, thisArg?: any): void;
}
