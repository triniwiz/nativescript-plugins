# @triniwiz/nativescript-markdown

Native markdown rendering for chat-style apps. Text can arrive a few characters at a time, and conversations can grow to many megabytes. Parsing runs in a shared Rust core built on [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark), and each platform lays the result out with its own text system. Rendering works the same on iOS, Android, Windows and Linux (GTK 4).

```bash
npm install @triniwiz/nativescript-markdown
```

## What it renders

- CommonMark, plus GitHub Flavored Markdown: tables, task lists, strikethrough, autolinks and footnotes.
- GitHub alerts (`> [!NOTE]`).
- Inline and display math (`$…$`, `$$…$$`). TeX is laid out in the core with [RaTeX](https://github.com/erweixin/RaTeX) and drawn as vector paths, so no fonts or web views are needed.
- Syntax colors in fenced code blocks for about 25 language families, including TypeScript, Rust, Swift, Kotlin, Java, C/C++, Go, Python, shell, SQL, JSON, YAML, HTML and CSS. The colors follow light and dark mode.
- Optional extensions: spoilers (`||hidden||`), mentions (`@handle`), superscript, subscript, definition lists, wiki links, heading attributes, smart punctuation and metadata blocks.
- Markdown that is still streaming. An unclosed `**`, fence or table renders as if it were already closed. When the closing text arrives, only the blocks that changed are updated.

Every view is accessible to the platform's screen reader: VoiceOver, TalkBack, Narrator or Orca. Headings, links, list markers and code blocks are announced as such.

## Showing markdown

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:md="@triniwiz/nativescript-markdown">
  <md:MarkdownView markdown="{{ reply }}" linkTap="onLinkTap" />
</Page>
```

```ts
import { LinkTapEventData } from '@triniwiz/nativescript-markdown';

export function onLinkTap(args: LinkTapEventData) {
  if (args.url.startsWith('app://')) {
    args.handled = true; // stop the link from opening in the browser
  }
}
```

## Streaming

Pass chunks to `append` as they arrive, and call `finish` when the stream ends. However many chunks arrive in a frame, the view parses and lays out at most once per frame. While the user stays at the bottom, the view keeps the newest text in view.

```ts
import { MarkdownView } from '@triniwiz/nativescript-markdown';

export async function streamReply(view: MarkdownView, response: Response) {
  view.clear();
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    view.append(decoder.decode(value, { stream: true }));
  }
  view.finish();
}
```

`setMarkdown(text, finished)` replaces the content. Pass `finished = false` to keep appending to it afterwards.

## Spoilers and mentions

Both are off by default, and `Extensions.ALL` leaves them out too. Turn them on with `extensions`:

```ts
import { Extensions, MentionTapEventData } from '@triniwiz/nativescript-markdown';

view.extensions = Extensions.DEFAULT | Extensions.SPOILERS | Extensions.MENTIONS;
view.on('mentionTap', (args: MentionTapEventData) => {
  openProfile(args.handle); // without the @
});
```

A spoiler stays hidden until it is tapped, and screen readers announce it as "spoiler" until then. Mentions are not matched inside code, links or e-mail addresses.

## Messages inside your own list

By default the view scrolls its own content. To place one message per row inside an app's `ListView` or `CollectionView`, set `scrollEnabled="false"`. The view then sizes itself to its content:

```xml
<md:MarkdownView markdown="{{ text }}" scrollEnabled="false" selectable="true" />
```

## Properties

| Property | Default | |
| --- | --- | --- |
| `markdown` | `''` | The whole content. |
| `extensions` | `Extensions.DEFAULT` | Bits from `Extensions`. `DEFAULT` is `GFM \| MATH \| SYNTAX_HIGHLIGHT`; drop `SYNTAX_HIGHLIGHT` to show code blocks in a single color. |
| `selectable` | `false` | Allows text selection. |
| `followEnd` | `true` | While streaming, keeps the end in view unless the user has scrolled away. |
| `scrollEnabled` | `true` | `false` sizes the view to its content. |

## Styling

The view reads `color`, `font-size` and `font-family`, plus:

```css
MarkdownView {
  link-color: #0a66c2;
  code-color: #c7254e;
  code-background-color: rgba(127, 127, 127, 0.12);
  quote-bar-color: #d0d7de;
  mention-color: #8250df; /* defaults to link-color */
  spoiler-color: #8c959f;
  block-spacing: 12;
}
```

## Composer

`MarkdownEditor` is a text input for writing markdown:
- syntax is highlighted as you type;
- lists, task lists and quotes continue when you press Enter;
- `run` applies formatting at the selection, so you can drive it from your own toolbar.

```xml
<md:MarkdownEditor hint="Message" markdownChange="onChange" styleChange="onStyle" />
```

```ts
import { Command, ComposerMark, MarkdownEditor, MarkdownStyle, StyleChangeEventData } from '@triniwiz/nativescript-markdown';

export function bold(editor: MarkdownEditor) {
  editor.run(Command.STRONG);
}

export function heading(editor: MarkdownEditor, level: number) {
  editor.run(Command.HEADING, level); // 0 removes the heading
}

export function link(editor: MarkdownEditor, url: string) {
  editor.run(Command.LINK, 0, url);
}

export function onStyle(args: StyleChangeEventData) {
  const isBold = (args.style & MarkdownStyle.STRONG) !== 0;
  const inList = (args.style & ComposerMark.LIST) !== 0;
  // update toolbar state
}
```

Commands: `STRONG`, `EMPHASIS`, `STRIKE`, `CODE`, `LINK`, `HEADING`, `QUOTE`, `BULLET`, `ORDERED`, `TASK`, `CODE_BLOCK`, `NEWLINE` (continues or ends the list or quote at the cursor), `TOGGLE_CHECKED`, `INDENT`, `OUTDENT`. A command that can't be applied at the selection returns `false`.

## License

Apache License Version 2.0

Math layout uses the RaTeX crates (MIT) and the KaTeX fonts (SIL Open Font License 1.1). The fonts are compiled into the native library. `THIRD_PARTY_NOTICES.txt` lists every bundled dependency.
