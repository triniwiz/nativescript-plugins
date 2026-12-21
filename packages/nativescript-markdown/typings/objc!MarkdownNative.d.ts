declare class NSCMarkdownComposerEdit extends NSObject {
	static alloc(): NSCMarkdownComposerEdit;
	static new(): NSCMarkdownComposerEdit;

	readonly range: NSRange;
	readonly selection: NSRange;
	readonly text: string;
}

declare class NSCMarkdownComposerTheme extends NSObject {
	static alloc(): NSCMarkdownComposerTheme;
	static new(): NSCMarkdownComposerTheme;

	readonly base: NSDictionary<string, any>;
	checkedColor: UIColor;
	codeBackground: UIColor;
	font: UIFont;
	headingScale: NSArray<number>;
	htmlColor: UIColor;
	linkColor: UIColor;
	quoteColor: UIColor;
	syntaxColor: UIColor;
	textColor: UIColor;

	attributesWithStylePayload(style: number, payload: number): NSDictionary<string, any>;
}

declare class NSCMarkdownTextView extends UITextView implements NSTextStorageDelegate {
	static alloc(): NSCMarkdownTextView;
	static new(): NSCMarkdownTextView;

	markdown: string;
	onStyleChanged: (p1: number) => void;
	theme: NSCMarkdownComposerTheme;

	initWithFrameTextContainer(frame: CGRect, textContainer: NSTextContainer): this;
	runArgUrl(command: number, arg: number, url: string): boolean;
	styleAt(offset: number): number;

	readonly debugDescription: string; // inherited from NSObjectProtocol
	readonly description: string; // inherited from NSObjectProtocol
	readonly hash: number; // inherited from NSObjectProtocol
	readonly isProxy: boolean; // inherited from NSObjectProtocol
	readonly superclass: typeof NSObject; // inherited from NSObjectProtocol
}

declare class NSCMarkdownTheme extends NSObject {
	static alloc(): NSCMarkdownTheme;
	static new(): NSCMarkdownTheme;

	blockSpacing: number;
	codeBackground: UIColor;
	codeTextColor: UIColor;
	font: UIFont;
	headingScale: NSArray<number>;
	indent: number;
	linkColor: UIColor;
	markBackground: UIColor;
	mentionColor: UIColor;
	monospaceFont: UIFont;
	quoteBarColor: UIColor;
	ruleColor: UIColor;
	scriptScale: number;
	spoilerColor: UIColor;
	syntaxColors: NSArray<UIColor>;
	tableBorderColor: UIColor;
	textColor: UIColor;
	readonly version: number;

	static readonly defaultSyntaxColors: NSArray<UIColor>;
}

declare class NSCMarkdownView extends UIView {
	static alloc(): NSCMarkdownView;
	static new(): NSCMarkdownView;

	readonly contentHeight: number;
	contentInset: UIEdgeInsets;
	followEnd: boolean;
	onLinkTap: (p1: string) => boolean;
	onMentionTap: (p1: string) => void;
	scrollEnabled: boolean;
	selectable: boolean;
	theme: NSCMarkdownTheme;

	append(chunk: string): void;
	clear(): void;
	configure(extensions: number, flags: number): void;
	finish(): void;
	flushNow(): void;
	linkAt(point: CGPoint): string;
	setMarkdownFinished(text: string, finished: boolean): void;
	tapLinkAt(point: CGPoint): boolean;
}
