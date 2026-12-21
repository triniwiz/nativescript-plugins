---
title: Markdown
description: Native markdown rendering for chat-style apps, with streaming, math, syntax colors and a markdown editor.
---

# Markdown

<PluginHeader />

Native markdown rendering for chat-style apps. Text can arrive a few characters at a time, and conversations can grow to many megabytes. Parsing runs in a shared Rust core, and each platform lays the result out with its own text system, so content renders the same on iOS, Android, Windows and Linux. The plugin has two views: `MarkdownView` displays markdown, and `MarkdownEditor` is a text input for writing it.

`MarkdownView` renders:

- CommonMark, plus GitHub Flavored Markdown: tables, task lists, strikethrough, autolinks and footnotes.
- Alerts (`> [!NOTE]`, `> [!TIP]`, `> [!IMPORTANT]`, `> [!WARNING]`, `> [!CAUTION]`).
- Inline and display math (`$…$`, `$$…$$`). TeX is laid out in the core and drawn as vector paths, so no fonts or web views are needed.
- Syntax colors in fenced code blocks for about 25 language families, including TypeScript, Rust, Swift, Kotlin, Java, C/C++, Go, Python, shell, SQL, JSON, YAML, HTML and CSS. The colors follow light and dark mode.
- Optional extensions: spoilers (`||hidden||`), mentions (`@handle`), superscript, subscript, definition lists, wiki links, heading attributes, smart punctuation and metadata blocks.
- Markdown that is still streaming. An unclosed `**`, fence or table renders as if it were already closed. When the closing text arrives, only the blocks that changed are updated.

Both views work with the platform's screen reader (VoiceOver, TalkBack, Narrator or Orca). Headings, links, list markers and code blocks are announced as such.

## Installation

```bash
npm install @triniwiz/nativescript-markdown
```

No platform setup is required. The native libraries (`MarkdownNative.xcframework` on iOS, `markdown-release.aar` on Android, `markdown.node` on Windows and Linux) ship with the plugin. iOS requires 13.0 or higher and Android `minSdk` 21.

## Usage

### Showing markdown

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

Links open in the browser unless a `linkTap` listener sets `handled` to `true`.

### Streaming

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

`finish` marks the stream complete, so open constructs such as an unclosed fence or a half-written table settle. `setMarkdown(text, finished)` replaces the content; pass `finished = false` to keep appending to it afterwards. Setting `markdown` also replaces whatever `append` built.

### Extensions

`extensions` is a set of bits from `Extensions`. The default, `Extensions.DEFAULT`, is `GFM | MATH | SYNTAX_HIGHLIGHT`. Drop `SYNTAX_HIGHLIGHT` to show code blocks in a single color:

```ts
import { Extensions } from '@triniwiz/nativescript-markdown';

view.extensions = Extensions.DEFAULT & ~Extensions.SYNTAX_HIGHLIGHT;
```

In XML, `extensions` takes the number. A negative value, which is the default, selects `Extensions.DEFAULT`.

### Spoilers and mentions

Both are off by default, and neither is included in `Extensions.ALL`. Turn them on with `extensions`:

```ts
import { Extensions, MentionTapEventData } from '@triniwiz/nativescript-markdown';

view.extensions = Extensions.DEFAULT | Extensions.SPOILERS | Extensions.MENTIONS;
view.on('mentionTap', (args: MentionTapEventData) => {
  openProfile(args.handle); // without the @
});
```

A spoiler stays hidden until it is tapped, and screen readers announce it as "spoiler" until then. Mentions are not matched inside code, links or e-mail addresses.

### Messages inside your own list

By default the view scrolls its own content. To place one message per row inside an app's `ListView` or `CollectionView`, set `scrollEnabled="false"`. The view then sizes itself to its content:

```xml
<md:MarkdownView markdown="{{ text }}" scrollEnabled="false" selectable="true" />
```

### Styling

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

Each CSS property also has a matching view property, for example `linkColor` and `blockSpacing`.

### Editor

`MarkdownEditor` is a text input for writing markdown:

- syntax is highlighted as you type;
- lists, task lists and quotes continue when you press Enter;
- `run` applies formatting at the selection, so you can drive it from your own toolbar.

```xml
<md:MarkdownEditor hint="Message" markdownChange="onChange" styleChange="onStyle" />
```

```ts
import { Command, ComposerMark, MarkdownChangeEventData, MarkdownEditor, MarkdownStyle, StyleChangeEventData } from '@triniwiz/nativescript-markdown';

export function bold(editor: MarkdownEditor) {
  editor.run(Command.STRONG);
}

export function heading(editor: MarkdownEditor, level: number) {
  editor.run(Command.HEADING, level); // 0 removes the heading
}

export function link(editor: MarkdownEditor, url: string) {
  editor.run(Command.LINK, 0, url);
}

export function onChange(args: MarkdownChangeEventData) {
  console.log(args.value);
}

export function onStyle(args: StyleChangeEventData) {
  const isBold = (args.style & MarkdownStyle.STRONG) !== 0;
  const inList = (args.style & ComposerMark.LIST) !== 0;
  // update toolbar state
}
```

A command that can't be applied at the selection returns `false`. The editor's `markdown` property follows what the user types, so it works with two-way binding.

## API

### MarkdownView

Extends `View`.

| Member | Type | Description |
| --- | --- | --- |
| `markdown` | `string` | The whole content. Setting it replaces what `append` built. Default `''`. |
| `extensions` | `number` | Bits from `Extensions`. Negative values select `Extensions.DEFAULT`. Default `-1`. |
| `selectable` | `boolean` | Allows text selection. Default `false`. |
| `followEnd` | `boolean` | While streaming, keeps the end in view unless the user has scrolled away from it. Default `true`. |
| `scrollEnabled` | `boolean` | `false` sizes the view to its content, for a message inside an app's own list. Default `true`. |
| `linkColor` | `Color` | Link color. CSS: `link-color`. |
| `codeColor` | `Color` | Code text color. Defaults to the text color. CSS: `code-color`. |
| `codeBackgroundColor` | `Color` | Background of inline code and code blocks. CSS: `code-background-color`. |
| `quoteBarColor` | `Color` | Bar beside block quotes. CSS: `quote-bar-color`. |
| `mentionColor` | `Color` | Mention color. Defaults to the link color. CSS: `mention-color`. |
| `spoilerColor` | `Color` | Fill over hidden spoiler text. CSS: `spoiler-color`. |
| `blockSpacing` | `CoreTypes.LengthType` | Space between blocks. CSS: `block-spacing`. Default `12`. |
| `append(chunk: string)` | `void` | Appends a streamed chunk. Layout happens at most once per frame however many chunks arrive. |
| `finish()` | `void` | Marks the stream complete so open constructs settle. |
| `clear()` | `void` | Removes all content. |
| `setMarkdown(text: string, finished?: boolean)` | `void` | Replaces the content. `finished = false` keeps it open for further `append` calls. |

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `linkTap` (`MarkdownView.linkTapEvent`) | `LinkTapEventData` (`url`, `handled`) | A link was tapped. Set `handled = true` to stop it from opening. |
| `mentionTap` (`MarkdownView.mentionTapEvent`) | `MentionTapEventData` (`handle`) | A mention was tapped, with `Extensions.MENTIONS` on. `handle` has no `@`. |

### MarkdownEditor

Extends `View`.

| Member | Type | Description |
| --- | --- | --- |
| `markdown` | `string` | The editor's text. Default `''`. |
| `hint` | `string` | Placeholder shown while the editor is empty. Default `''`. |
| `editable` | `boolean` | Whether the user can edit the text. Default `true`. |
| `run(command: CommandValue, arg?: number, url?: string)` | `boolean` | Applies a `Command` at the selection. Returns `false` when it doesn't apply there. |

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `markdownChange` (`MarkdownEditor.markdownChangeEvent`) | `MarkdownChangeEventData` (`value`) | The text changed, by typing or by `run`. |
| `styleChange` (`MarkdownEditor.styleChangeEvent`) | `StyleChangeEventData` (`style`) | The styles at the cursor changed. `style` holds `MarkdownStyle` and `ComposerMark` bits. |

### Command

Passed to `MarkdownEditor.run`.

| Command | Description |
| --- | --- |
| `STRONG`, `EMPHASIS`, `STRIKE`, `CODE` | Toggles bold, italic, strikethrough or inline code. |
| `LINK` | Turns the selection into a link to `url`. With an empty `url`, a `url` placeholder is inserted and selected. Inside a link, removes it. |
| `HEADING` | Sets the heading level to `arg`. `0` removes the heading. |
| `QUOTE`, `BULLET`, `ORDERED`, `TASK` | Toggles a block quote, bulleted list, numbered list or task list. |
| `CODE_BLOCK` | Toggles a fenced code block. |
| `NEWLINE` | Continues or ends the list or quote at the cursor, as Enter does. |
| `TOGGLE_CHECKED` | Checks or unchecks the task at the cursor. |
| `INDENT`, `OUTDENT` | Indents or outdents the selected list items. |

### Extensions

| Bit | Description |
| --- | --- |
| `TABLES`, `FOOTNOTES`, `STRIKETHROUGH`, `TASKLISTS`, `AUTOLINKS` | GitHub Flavored Markdown features. |
| `ALERTS` | `> [!NOTE]` style alerts. |
| `MATH` | `$…$` and `$$…$$` math. |
| `SYNTAX_HIGHLIGHT` | Syntax colors in fenced code blocks. |
| `HEADING_ATTRIBUTES` | `{#id .class}` after a heading. |
| `SUPERSCRIPT`, `SUBSCRIPT` | Superscript and subscript. |
| `DEFINITION_LISTS` | Definition lists. |
| `WIKILINKS` | `[[Page]]` links. |
| `SMART_PUNCTUATION` | Curly quotes, dashes and ellipses. |
| `METADATA_BLOCKS` | Front matter blocks. |
| `SPOILERS` | `\|\|hidden\|\|` spoilers. Not in `ALL`. |
| `MENTIONS` | `@handle` mentions. Not in `ALL`. |
| `GFM` | `TABLES \| FOOTNOTES \| STRIKETHROUGH \| TASKLISTS \| ALERTS \| AUTOLINKS`. |
| `DEFAULT` | `GFM \| MATH \| SYNTAX_HIGHLIGHT`. |
| `ALL` | Every bit except `SPOILERS` and `MENTIONS`. |

### MarkdownStyle and ComposerMark

Bits reported in `StyleChangeEventData.style`.

| Enum | Bits |
| --- | --- |
| `MarkdownStyle` | `STRONG`, `EMPHASIS`, `STRIKE`, `CODE`, `LINK`, `IMAGE`, `SUPERSCRIPT`, `SUBSCRIPT`, `MATH`, `MATH_DISPLAY`, `FOOTNOTE_REF`, `UNDERLINE`, `MARK`, `HTML`, `TOKEN`, `SPOILER`, `MENTION` |
| `ComposerMark` | `SYNTAX`, `URL`, `HEADING`, `QUOTE`, `LIST`, `CODE_BLOCK`, `TABLE`, `RULE`, `TASK`, `CHECKED`, `METADATA`, `FOOTNOTE` |

`SyntaxToken` lists the token kinds used for code syntax colors: `KEYWORD`, `STRING`, `COMMENT`, `NUMBER`, `TYPE`, `FUNCTION`, `CONSTANT`, `ATTRIBUTE`, `PROPERTY`, `TAG`, `VARIABLE`, `INSERTED`, `DELETED`.

## Platform notes

| Platform | `MarkdownView` | `MarkdownEditor` |
| --- | --- | --- |
| iOS | `NSCMarkdownView`, a `UIView` around a `UICollectionView` | `NSCMarkdownTextView`, a `UITextView` |
| Android | `io.github.triniwiz.plugins.markdown.MarkdownView`, a `FrameLayout` around a `RecyclerView` | `io.github.triniwiz.plugins.markdown.MarkdownEditText`, an `EditText` |
| Windows | A `ScrollViewer` over a `StackPanel` with one element per block | A `RichEditBox` |
| Linux | A `GtkScrolledWindow` over a `GtkBox` with one widget per block | A `GtkTextView` |

- Only blocks near the screen hold their text, so long conversations stay cheap to keep on screen.
- Android adds `androidx.recyclerview:recyclerview` to the app's dependencies.

## Windows and Linux

`MarkdownView` and `MarkdownEditor` work on Windows and Linux with the same API as on iOS and Android. Both run on the same core, loaded as a Node-API module (`markdown.node`). No setup is required.

### Setup

| Platform | What ships | Requirements |
| --- | --- | --- |
| Linux | `platforms/linux/lib/{x64,arm64}/markdown.node`. The CLI copies it into the app's `lib` folder. | x64 or arm64, glibc 2.28 or newer. GTK 4 is used from the running app, so `markdown.node` does not link it. |
| Windows | `platforms/windows/{x64,arm64}/markdown.node`. The plugin's `plugin.targets` copies it next to the app's executable. | x64 or arm64. The C runtime is linked statically, so no extra runtime is needed. |

`THIRD_PARTY_NOTICES.txt` is shipped next to the binaries and lists every bundled dependency.

### Building the native modules

The package ships prebuilt modules for Windows and Linux (x64 and arm64). `build.sh` builds `markdown.node` and copies it and the notices into `platforms/`:

```bash
cd packages/nativescript-markdown/src-native/desktop
./build.sh linux                     # platforms/linux/lib/{x64,arm64}, in Docker or Podman
./build.sh linux arm64               # one architecture
./build.sh x86_64-pc-windows-msvc    # platforms/windows/x64
./build.sh aarch64-pc-windows-msvc   # platforms/windows/arm64
./build.sh host                      # target/node, for local tests
```

Linux builds run in a container from any OS and target glibc 2.28. Windows builds need Rust with the MSVC target. `FEATURES` is passed to Cargo.

The tests run with Node against a local build: `./build.sh host && node --test __test__/*.test.mjs`. `FEATURES=bench ./build.sh host` adds the hooks used by `node bench/bench.mjs` and by the tests that need them.

