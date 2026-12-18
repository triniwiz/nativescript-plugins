---
title: PDF
description: Display PDF documents and generate new ones with text, shapes, images and tables.
---

# PDF

<PluginHeader />

A PDF viewer and a PDF generator sharing one rendering core. Both platforms use [PDFium](https://pdfium.googlesource.com/pdfium/) through a Rust layer built on `pdfium-render`, so documents render and are generated identically on iOS and Android. The document API follows [jsPDF](https://github.com/parallax/jsPDF) and its `autoTable` plugin: draw text, shapes and images at coordinates, add pages, and lay out paginated tables.

## Installation

```bash
npm install @triniwiz/nativescript-pdf
```

No platform setup is required. The native libraries (`PdfNative.xcframework` and `pdfium.xcframework` on iOS, `pdf-release.aar` on Android) ship with the plugin. Android requires `minSdk` 21.

## Usage

### Viewing a PDF

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:pdf="@triniwiz/nativescript-pdf">
  <GridLayout>
    <pdf:PDFView
      src="~/assets/manual.pdf"
      documentLoaded="onDocumentLoaded"
      documentError="onDocumentError"
      pageChanged="onPageChanged" />
  </GridLayout>
</Page>
```

```ts
import { EventData } from '@nativescript/core';
import { PDFView, PDFViewErrorEventData, PDFViewPageChangedEventData } from '@triniwiz/nativescript-pdf';

export function onDocumentLoaded(args: EventData) {
  const view = args.object as PDFView;
  console.log('pages', view.pageCount);
}

export function onDocumentError(args: PDFViewErrorEventData) {
  console.error(args.error);
}

export function onPageChanged(args: PDFViewPageChangedEventData) {
  console.log('page', args.currentPage);
}
```

`src` accepts an `http(s)://` URL, a path starting with `~/` (resolved against the app folder) or an absolute file path. To show bytes you already have, call `loadFromBuffer`:

```ts
import { PDFView } from '@triniwiz/nativescript-pdf';

export async function showInvoice(view: PDFView, token: string) {
  const response = await fetch('https://example.com/api/invoice.pdf', {
    headers: { Authorization: `Bearer ${token}` },
  });
  view.loadFromBuffer(await response.arrayBuffer());
}
```

The viewer supports pinch zoom, link taps, text selection and search, and, on Android, double-tap zoom. Layout, navigation and zoom are configurable from XML or code:

```xml
<pdf:PDFView
  src="https://example.com/catalogue.pdf"
  fitMode="page"
  scrollDirection="horizontal"
  pagingEnabled="true"
  maxZoom="8"
  loadProgress="onLoadProgress" />
```

```css
PDFView {
  page-spacing: 12;
  page-background-color: #ffffff;
}
```

```ts
import { PDFView, PDFViewLoadProgressEventData } from '@triniwiz/nativescript-pdf';

export function onLoadProgress(args: PDFViewLoadProgressEventData) {
  if (args.progress >= 0) {
    console.log(`downloaded ${Math.round(args.progress * 100)}%`);
  }
}

export function showLastPage(view: PDFView) {
  view.goToPage(view.pageCount);
  view.zoomTo(2);
}
```

#### Large documents

The viewer is built for documents with thousands of pages or hundreds of megabytes:

- URLs are downloaded to a temporary file and opened from disk, so the file is never held in memory. Progress is reported through `loadProgress`. Setting a new `src`, assigning `document` or disposing the view cancels a pending download or load; its result is discarded.
- Files are streamed from disk: PDFium reads the blocks it needs, so opening a file never loads it into memory.
- Large buffers passed to `loadFromBuffer` or `PDFDocument.fromBuffer` are written to a temporary file that lives as long as the document, and streamed from disk (all buffers on Android, buffers of 32 MB or more on iOS). On iOS smaller buffers are copied once and read in place.
- Only the visible pages and their neighbours have views or bitmaps. Page sizes are read once when the document opens.
- While scrolling quickly, pages show low-resolution previews; full-resolution content is drawn when scrolling slows down. When zoomed in, only the visible tiles are rendered at the zoom level, never the whole page.
- Bitmap caches are bounded by memory size and are trimmed when the system reports memory pressure.
- Search runs in the background on a second instance of the document opened from the same file or bytes, so scrolling and rendering are not blocked, and pages parsed for the search are released when it ends. Highlights are drawn only for the visible pages.

### Links

Tapping a link emits `linkTap`. Unless a handler sets `cancel`, the view scrolls to an internal destination or opens an external URL with `Utils.openUrl`. Set `linksEnabled="false"` to ignore links.

```ts
import { PDFViewLinkTapEventData } from '@triniwiz/nativescript-pdf';

export function onLinkTap(args: PDFViewLinkTapEventData) {
  if (args.link.url?.startsWith('https://example.com/')) {
    args.cancel = true;
    openInAppBrowser(args.link.url);
  }
}
```

### Search

`search()` highlights matches as pages are searched and selects the first match. `nextMatch()` and `previousMatch()` scroll to and emphasize the current match.

```xml
<pdf:PDFView id="viewer" src="~/assets/manual.pdf"
  searchProgress="onSearchProgress" searchFinished="onSearchFinished" searchMatchChanged="onMatchChanged" />
```

```css
PDFView {
  search-highlight-color: rgba(255, 214, 0, 0.4);
  search-current-color: rgba(255, 120, 0, 0.55);
}
```

```ts
import { PDFView, PDFViewSearchFinishedEventData, PDFViewSearchMatchChangedEventData } from '@triniwiz/nativescript-pdf';

export function find(view: PDFView, query: string) {
  view.search(query, { matchCase: false, wholeWord: false });
}

export function onSearchFinished(args: PDFViewSearchFinishedEventData) {
  console.log(`${args.matchCount} matches for "${args.query}"`, args.cancelled ? '(cancelled)' : '');
}

export function onMatchChanged(args: PDFViewSearchMatchChangedEventData) {
  const view = args.object as PDFView;
  console.log(`match ${args.index + 1} of ${view.searchMatches.length} on page ${args.match?.page}`);
}
```

### Text selection

Long-press selects a word; drag the handles to extend the selection, and copy it from the system menu. Tapping elsewhere clears it.

```ts
import { PDFViewSelectionChangedEventData } from '@triniwiz/nativescript-pdf';

export function onSelectionChanged(args: PDFViewSelectionChangedEventData) {
  console.log(args.text ? `page ${args.page}: ${args.text}` : 'selection cleared');
}
```

Set `textSelectionEnabled="false"` to turn selection off, or `copyEnabled="false"` to keep selection but hide the Copy action and ignore the copy shortcut.

### Interaction and layers

Every interaction and render layer can be switched at runtime, from markup or code. Changes apply immediately, also after a document has loaded, and a switch that is off adds no per-frame work.

```xml
<pdf:PDFView src="~/assets/report.pdf"
  zoomEnabled="false" doubleTapZoomEnabled="false" scrollEnabled="true"
  copyEnabled="false" searchHighlightsEnabled="false"
  annotationsEnabled="true" formsEnabled="true" />
```

- `zoomEnabled` turns pinch and Ctrl + wheel zoom on or off; `zoom` and `zoomTo` keep working.
- `doubleTapZoomEnabled` turns double-tap zoom on or off; double-tap switches between the fit zoom and 2.5×. When it is off, taps on links are reported straight away instead of after the double-tap timeout.
- `scrollEnabled` turns user scrolling and flinging on or off; `goToPage`, `goTo` and match navigation still scroll.
- `searchHighlightsEnabled` hides match highlights; the search still runs and emits its events.
- `annotationsEnabled` and `formsEnabled` control whether annotations and form fields are drawn. Until they are set, the view follows the document's `annotations` and `forms` options. Changing them re-renders the visible pages.

### Outline and thumbnails

```ts
import { PDFOutlineItem, PDFView } from '@triniwiz/nativescript-pdf';

export function openChapter(view: PDFView, title: string) {
  const find = (items: PDFOutlineItem[]): PDFOutlineItem | undefined =>
    items.map((item) => (item.title === title ? item : find(item.children ?? []))).find(Boolean);
  const chapter = find(view.getOutline());
  if (chapter?.destination) {
    view.goTo(chapter.destination);
  }
}

export async function thumbnail(view: PDFView, page: number) {
  return view.renderThumbnail(page, 120, 160); // ImageSource
}
```

### Creating a PDF

A new `PDFDocument` starts with one A4 portrait page. Coordinates are measured from the top-left corner of the page in the document's units (millimetres by default).

```ts
import { ImageSource, knownFolders, path } from '@nativescript/core';
import { PDFDocument, PDFView, PdfImage } from '@triniwiz/nativescript-pdf';

export async function buildInvoice(view: PDFView) {
  const doc = new PDFDocument();

  doc.setFontSize(24);
  doc.setFontColor(33, 33, 33);
  doc.text('Invoice #1042', 20, 20);

  doc.setFontSize(12);
  doc.setFont('helvetica', 'bold');
  doc.text('Billed to', 20, 35);
  doc.setFont('helvetica', 'normal');
  doc.text('Jane Doe, 1 Main Street', 20, 42, { maxWidth: 80 });

  const logo = await ImageSource.fromUrl('https://example.com/logo.png');
  const image = await PdfImage.fromAsync(logo);
  doc.addImage(image, 160, 12, 30, 30);

  doc.setDrawColor(200, 200, 200);
  doc.setLineWidth(0.5);
  doc.rect(15, 55, doc.width - 30, 0.1);

  const end = doc.table({
    startY: 60,
    theme: 'striped',
    head: [['Item', 'Qty', 'Price']],
    body: [
      ['Design', '1', '$1,200.00'],
      ['Development', '40', '$4,000.00'],
    ],
    foot: [['Total', '', '$5,200.00']],
    headStyles: { fillColor: [41, 128, 185], textColor: 255, fontStyle: 'bold' },
    columnStyles: { 2: { horizontalAlign: 'right' } },
  });

  doc.text('Thank you for your business.', 20, end.y + 10);

  doc.addPage('a4', 'landscape');
  doc.text('Terms and conditions', 20, 20);

  const file = path.join(knownFolders.documents().path, 'invoice.pdf');
  await doc.save(file);

  view.document = doc;
}
```

To display a generated document, assign it to `PDFView.document` after the view has loaded (for example in its `loaded` event).

### Opening and editing a PDF

`PDFDocument.open` opens an existing file for reading and editing. Drawing methods apply to the current page, which `setPage` selects. Pages are 1-based throughout.

```ts
import { knownFolders, path } from '@nativescript/core';
import { PDFDocument } from '@triniwiz/nativescript-pdf';

export async function stampAndMerge(contract: string, appendix: string) {
  const doc = await PDFDocument.open(contract);
  for (let page = 1; page <= doc.pageCount; page++) {
    doc.setPage(page);
    doc.setFontColor(200, 0, 0);
    doc.text('APPROVED', 120, 20);
  }

  const extra = await PDFDocument.open(appendix);
  doc.importPages(extra, [1, 2]);
  extra.close();

  doc.setProperties({ title: 'Signed contract', modificationDate: new Date() });
  doc.setOutline([
    { title: 'Contract', destination: { page: 1 } },
    { title: 'Appendix', destination: { page: doc.pageCount - 1 } },
  ]);

  const file = path.join(knownFolders.documents().path, 'signed.pdf');
  await doc.save(file, {
    encryption: { userPassword: 'secret', ownerPassword: 'owner', permissions: ['print'] },
  });
  doc.close();

  const reopened = await PDFDocument.open(file, 'secret');
  console.log(reopened.isEncrypted, reopened.permissions); // true ['print']
}
```

```ts
const doc = await PDFDocument.fromBuffer(await response.arrayBuffer());
const text = doc.getText(1);
// NativeScript 8.9 has no global AbortController on iOS and Android; any AbortSignal-shaped object works.
const controller = typeof AbortController !== 'undefined' ? new AbortController() : undefined;
const matches = await doc.search('invoice', {
  signal: controller?.signal,
  onPage: (page, found, searched, total) => console.log(`${searched}/${total}`),
});
const preview = await doc.renderPage(1, { width: 600 }); // ImageSource
const firstThree = doc.extractPages([1, 2, 3]);
const bytes = await firstThree.output();
```

The package ships no Angular, Vue, React or Svelte bindings. Register `PDFView` yourself as shown in [Registering a view yourself](/guide/frameworks#registering-a-view-yourself); `PDFDocument` and `PdfImage` are plain classes and work everywhere.

## API

### PDFView

Extends `View`.

| Member | Type | Description |
| --- | --- | --- |
| `src` | `string` | URL, `~/` path or absolute path of the PDF to load. Setting an empty string clears the view. |
| `document` | `PDFDocument` | The displayed document. Set it to show a generated document; after loading from `src`, it holds the loaded document. |
| `currentPage` | `number` (read-only) | 1-based page that fills most of the viewport. |
| `pageCount` | `number` (read-only) | Number of pages in the displayed document, `0` when none is loaded. |
| `zoom` | `number` | Current zoom scale, where `1` fits the page per `fitMode`. Setting it zooms around the centre of the view without animation. Default `1`. |
| `minZoom` | `number` | Smallest zoom scale. Default `1`. |
| `maxZoom` | `number` | Largest zoom scale. Default `5`. |
| `fitMode` | `'width' \| 'page'` | `width` fits the page width to the view; `page` fits the whole page. Default `'width'`. |
| `scrollDirection` | `'vertical' \| 'horizontal'` | Direction pages are laid out and scrolled in. Default `'vertical'`. |
| `pagingEnabled` | `boolean` | Snaps scrolling to page boundaries. Default `false`. |
| `pageSpacing` | `number` | Gap between pages in DIPs. CSS: `page-spacing`. Default `16`. |
| `pageBackgroundColor` | `Color` | Colour drawn behind each page while it renders. CSS: `page-background-color`. Default white. |
| `loadFromBuffer(value: ArrayBuffer \| Uint8Array, password?: string)` | `void` | Loads a PDF from bytes. Pass `password` for encrypted files. |
| `goToPage(page: number, animated?: boolean)` | `void` | Scrolls to a 1-based page. `animated` defaults to `true`. |
| `zoomTo(scale: number, animated?: boolean)` | `void` | Zooms around the centre of the view, clamped to `minZoom`/`maxZoom`. `animated` defaults to `true`. Before a document is loaded, the scale is applied once it loads. |
| `goTo(destination: PDFDestination, animated?: boolean)` | `void` | Scrolls so the destination point is at the top-left of the view; without `x`/`y`, to the start of the page. `zoom` is ignored. |
| `documentOptions` | `PDFDocumentOptions` | Options for documents the view opens itself from `src` or `loadFromBuffer`. Applies to the next load. |
| `zoomEnabled` | `boolean` | Pinch and Ctrl + wheel zoom. `zoom` and `zoomTo` work either way. Default `true`. |
| `doubleTapZoomEnabled` | `boolean` | Double-tap zoom. When off, link taps are not delayed waiting for a second tap. Default `true`. |
| `scrollEnabled` | `boolean` | User scrolling and flinging. `goToPage`, `goTo` and `nextMatch`/`previousMatch` scroll either way. Default `true`. |
| `linksEnabled` | `boolean` | Handles link taps. Default `true`. |
| `textSelectionEnabled` | `boolean` | Long-press selects text. Default `true`. |
| `copyEnabled` | `boolean` | Offers Copy for a selection and handles the copy shortcut. Selection and `selectedText` keep working. Default `true`. |
| `searchHighlightsEnabled` | `boolean` | Draws search highlights. Searches run and report either way. Default `true`. |
| `annotationsEnabled` | `boolean` | Draws annotations other than form fields. Unset until assigned, following the document's `annotations` option (default `true`). |
| `formsEnabled` | `boolean` | Draws form fields. Unset until assigned, following the document's `forms` option (default `true`). |
| `selectedText` | `string` (read-only) | Selected text, empty when nothing is selected or when `enforcePermissions` is set and the document does not allow copying. |
| `clearSelection()` | `void` | Clears the selection. |
| `search(query: string, options?: { matchCase?, wholeWord?, startPage? })` | `void` | Starts a search, replacing a running one. Without `startPage`, starts at the current page and wraps around. |
| `cancelSearch()` | `void` | Stops a running search and keeps the matches found so far. |
| `clearSearch()` | `void` | Stops the search and removes all highlights. |
| `nextMatch(animated?: boolean)` / `previousMatch(animated?: boolean)` | `void` | Selects and scrolls to the next or previous match, wrapping around. |
| `searchMatches` | `PDFSearchMatch[]` (read-only) | Matches found so far, in search order. |
| `searchMatchIndex` | `number` (read-only) | Index of the current match in `searchMatches`, `-1` when none. |
| `searchHighlightColor` | `Color` | Fill for matches. CSS: `search-highlight-color`. |
| `searchCurrentColor` | `Color` | Fill for the current match. CSS: `search-current-color`. |
| `getOutline()` | `PDFOutlineItem[]` | Outline (bookmarks) of the displayed document. |
| `renderThumbnail(page: number, maxWidth: number, maxHeight: number)` | `Promise<ImageSource>` | Renders a page to fit in `maxWidth`×`maxHeight` pixels, off the main thread. |

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `documentLoaded` (`PDFView.documentLoadedEvent`) | `EventData` | A document from `src` or `loadFromBuffer` finished loading. `view.document` is set. |
| `documentError` (`PDFView.documentErrorEvent`) | `PDFViewErrorEventData` (`error`) | Loading failed. `error` is the native error. |
| `pageChanged` (`PDFView.pageChangedEvent`) | `PDFViewPageChangedEventData` (`currentPage`) | The visible page changed. Pages are 1-based. |
| `zoomChanged` (`PDFView.zoomChangedEvent`) | `PDFViewZoomChangedEventData` (`zoom`) | The zoom scale changed, from a gesture or from code. |
| `loadProgress` (`PDFView.loadProgressEvent`) | `PDFViewLoadProgressEventData` (`loaded`, `total`, `progress`) | Download progress for a URL `src`. `loaded` and `total` are bytes; `total` and `progress` are `-1` when the server sends no length, otherwise `progress` runs from `0` to `1`. |
| `linkTap` (`PDFView.linkTapEvent`) | `PDFViewLinkTapEventData` (`link`, `cancel`) | A link was tapped. Set `cancel = true` to stop the default navigation. |
| `searchProgress` (`PDFView.searchProgressEvent`) | `PDFViewSearchProgressEventData` (`query`, `pagesSearched`, `pageCount`, `matchCount`) | Emitted at most every 100 ms while searching, and once at the end. |
| `searchFinished` (`PDFView.searchFinishedEvent`) | `PDFViewSearchFinishedEventData` (`query`, `matchCount`, `cancelled`) | The search completed or was cancelled. |
| `searchMatchChanged` (`PDFView.searchMatchChangedEvent`) | `PDFViewSearchMatchChangedEventData` (`index`, `match`) | The current match changed; `index` is `-1` and `match` `null` when the search is cleared. |
| `selectionChanged` (`PDFView.selectionChangedEvent`) | `PDFViewSelectionChangedEventData` (`text`, `page`, `rects`) | The selection changed. When it is cleared, `text` is empty, `page` is `0` and `rects` is empty. |

### PDFDocument

```ts
new PDFDocument(options?: PDFDocumentOptions)
PDFDocument.open(path: string, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument>
PDFDocument.openSync(path: string, password?: string, options?: PDFDocumentOptions): PDFDocument
PDFDocument.fromBuffer(data: ArrayBuffer | Uint8Array, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument>
```

`units` sets the unit for drawing and page sizes: drawing methods (including `link` and `textWithLink`), `getPageSize`, `width` and `height`. Default `'mm'`, also for opened documents. Everything read back (link rects and destinations, outline destinations, search rects) is in PDF points from the page's top-left corner, with the crop box and rotation applied, and `linkAt` takes its point in that same space.

#### PDFDocumentOptions

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `units` | `'mm' \| 'cm' \| 'inches' \| 'points'` | `'mm'` | Unit for drawing and page sizes. |
| `readOnly` | `boolean` | `false` | Drawing, page operations (insert, delete, move, rotate, import, append), `link`, `textWithLink`, `setOutline` and `setProperties` throw. `output`, `save` and `extractPages` still work, since they produce copies. |
| `annotations` | `boolean` | `true` | Default for `renderPage`'s `annotations` option, for thumbnails and for views showing the document. |
| `forms` | `boolean` | `true` | The same for form fields. |
| `enforcePermissions` | `boolean` | `false` | Applies an encrypted file's restrictions. Without `copy`, views offer no Copy and `selectedText` stays empty, while `getText` and `search` still work. Without `modify`, drawing and `setProperties` throw; without `assemble`, page operations and `setOutline` throw; without `annotate`, `link` throws. `textWithLink` needs both `modify` and `annotate`. `print` is not enforced. |

`open` and `fromBuffer` parse off the main thread; paths may start with `~/`. They reject with `Incorrect password` for a missing or wrong password.

Drawing methods return the document, so calls can be chained.

#### Properties

| Property | Type | Description |
| --- | --- | --- |
| `width` | `number` (read-only) | Width of the current page. |
| `height` | `number` (read-only) | Height of the current page. |
| `native` | `NSCPdfDocument \| io.github.triniwiz.plugins.pdf.PdfDocument` (read-only) | The underlying native document. |
| `pageCount` | `number` (read-only) | Number of pages. |
| `currentPage` | `number` (read-only) | 1-based page that drawing methods target. |
| `isEncrypted` | `boolean` (read-only) | Whether the opened file is encrypted. |
| `permissions` | `PDFPermission[]` (read-only) | Granted permissions: `'print'`, `'modify'`, `'copy'`, `'annotate'`, `'fillForms'`, `'accessibility'`, `'assemble'`, `'printHighQuality'`. |
| `willDrawPage` | `(data: HookData) => void` | Table hook called before a table draws on a page. |
| `didDrawPage` | `(data: HookData) => void` | Table hook called after a table draws on a page. Useful for headers and footers. |
| `willDrawCell` | `(data: CellHookData) => boolean` | Table hook called before each cell. Edit `data.content` to change the text; return `false` to skip drawing the cell. |
| `didDrawCell` | `(data: CellHookData) => void` | Table hook called after each cell. Useful for drawing images or shapes inside cells. |

Set the hooks before calling `table()`.

#### Pages

| Method | Returns | Description |
| --- | --- | --- |
| `addPage(size?: PageSize, orientation?: 'portrait' \| 'landscape')` | `this` | Appends a page and makes it current. Defaults to A4 portrait. |
| `count()` | `number` | Number of pages. |
| `getHeight()` | `number` | Same as `height`. |
| `setPage(page: number)` | `this` | Makes a page current for drawing. |
| `getPageSize(page: number)` | `{ width, height }` | Page size in the document's units, rotation applied. |
| `getPageLabel(page: number)` | `string \| null` | The page's label (for example `'iv'`), if the document defines labels. |
| `insertPage(page: number, size?: PageSize, orientation?)` | `this` | Inserts a blank page so it becomes `page`. Pass `pageCount + 1` to append. |
| `deletePage(page: number)` / `deletePages(page: number, count: number)` | `this` | Removes pages. |
| `movePages(pages: number[], to: number)` | `this` | Moves the pages, in order, so the first lands at `to`. |
| `getPageRotation(page: number)` / `setPageRotation(page: number, rotation: 0 \| 90 \| 180 \| 270)` | `PDFRotation` / `this` | Clockwise page rotation in degrees. |

#### Merging and splitting

| Method | Returns | Description |
| --- | --- | --- |
| `importPages(source: PDFDocument, pages?: number[], insertAt?: number)` | `this` | Copies pages (default all) from another document, appended or inserted at `insertAt`. |
| `append(source: PDFDocument)` | `this` | Appends every page of `source`. |
| `extractPages(pages: number[])` | `PDFDocument` | A new document with copies of the given pages. |

#### Links

`PDFLinkTarget` is `{ url: string }` or a `PDFDestination` (`{ page, x?, y?, zoom? }`, where `x` and `y` are points).

| Method | Returns | Description |
| --- | --- | --- |
| `link(x, y, width, height, target: PDFLinkTarget)` | `this` | Adds a link area on the current page. |
| `textWithLink(text, x, y, target: PDFLinkTarget & TextOptions)` | `this` | Draws text and covers each drawn line with a link. |
| `getLinks(page: number)` | `PDFLink[]` | Links on a page: `{ page, rect, url? , destination? }`. |
| `linkAt(page: number, x: number, y: number)` | `PDFLink \| null` | The link under a point, in PDF points from the page's top-left (the space `getLinks` returns). |

```ts
doc.textWithLink('Read the docs', 20, 40, { url: 'https://docs.nativescript.org' });
doc.textWithLink('Go to chapter 2', 20, 50, { page: 5 });
doc.link(20, 60, 50, 8, { page: 1, y: 0 });
```

#### Outline and properties

| Method | Returns | Description |
| --- | --- | --- |
| `getOutline()` / `setOutline(items: PDFOutlineItem[])` | `PDFOutlineItem[]` / `this` | Reads or replaces the bookmarks. An item is `{ title, destination?, url?, open?, children? }`. |
| `getProperties()` / `setProperties(properties: PDFProperties)` | `PDFProperties` / `this` | Reads or writes `title`, `subject`, `author`, `keywords`, `creator`, `producer`, `creationDate` and `modificationDate`. Omitted keys are left unchanged; `null` or `''` removes a key. |

#### Text, search and rendering

| Method | Returns | Description |
| --- | --- | --- |
| `getText(page: number)` | `string` | Text of a page. |
| `search(query: string, options?: PDFSearchOptions)` | `Promise<PDFSearchMatch[]>` | Searches every page in the background. Options: `matchCase`, `wholeWord`, `startPage` (wraps around), `signal` (an `AbortSignal`; aborting rejects with an `AbortError`) and `onPage(page, matches, pagesSearched, pageCount)`, called for every page searched, with an empty array for pages without matches. A match is `{ page, index, length, rects }`, with one rect per line. |
| `renderPage(page: number, options?: PDFRenderOptions)` | `Promise<ImageSource>` | Renders a page off the main thread. Options: `scale` (pixels per point, default `1`), or `width` / `height` to fit in, `annotations` and `forms` (default: the document's options, `true` unless set) and `background` (default white, `null` for transparent). |
| `renderPageSync(page: number, options?: PDFRenderOptions)` | `ImageSource` | Same, on the calling thread. |

`PageSize` is one of `'a0'`–`'a10'`, `'b0'`–`'b10'`, `'c0'`–`'c10'`, `'dl'`, `'letter'`, `'government-letter'`, `'legal'`, `'junior-legal'`, `'ledger'`, `'tabloid'`, `'credit-card'`, or a custom `[width, height]` in millimetres.

#### Text and fonts

| Method | Returns | Description |
| --- | --- | --- |
| `text(text: string, x: number, y: number, options?: TextOptions)` | `this` | Draws text at `x`, `y`. |
| `setFontSize(value: number)` | `this` | Sets the font size in points. |
| `getFontSize()` | `number` | Current font size. |
| `setFontColor(r, g, b, a = 255)` | `this` | Sets the text color. Components are 0–255. |
| `setFont(fontName: string, fontStyle: string, fontWeight?: string)` | `this` | Selects a font. Built-in families are `helvetica` (default), `times` and `courier`; styles are `normal`, `bold`, `italic` and `bolditalic`. |
| `addFont(postScriptNameOrFilePath: string \| File, id: string, fontStyle: string, fontWeight = 'normal', encoding = 'Identity-H')` | `this` | Registers a TrueType font under `id`, then select it with `setFont(id, fontStyle)`. Pass an absolute path, a `~/` path or a `File`, or the name of a file added with `addFileToVFS`. `encoding` is `'Identity-H'`, `'StandardEncoding'`, `'MacRomanEncoding'` or `'WinAnsiEncoding'`. |
| `addFileToVFS(filename: string, filecontent: string)` | `this` | Stores base64 file content (for example a font) under `filename` in the document's virtual file system. |
| `existsFileInVFS(filename: string)` | `boolean` | Whether `filename` was added to the virtual file system. |
| `getFileFromVFS(filename: string)` | `string` | Base64 content stored under `filename`. |

```ts
import { knownFolders, path } from '@nativescript/core';

doc.addFont(path.join(knownFolders.currentApp().path, 'fonts/Inter-Regular.ttf'), 'Inter', 'normal');
doc.setFont('Inter', 'normal');
doc.text('Custom font', 20, 20);
```

#### TextOptions

| Option | Type | Default | Description |
| --- | --- | --- | --- |
| `align` | `'left' \| 'center' \| 'right' \| 'justify'` | `'left'` | Horizontal alignment relative to `x`. `justify` spreads the words of every wrapped line except the last of each paragraph across `maxWidth`. |
| `baseline` | `'alphabetic' \| 'ideographic' \| 'bottom' \| 'top' \| 'middle' \| 'hanging'` | `'alphabetic'` | Vertical alignment relative to `y`. |
| `angle` | `number \| [a, b, c, d, e, f]` | | Rotation in degrees, or a transformation matrix. |
| `rotationDirection` | `'cw' \| 'ccw'` | `'cw'` | Direction for `angle`. |
| `charSpace` | `number` | `0` | Extra space between characters. |
| `horizontalScale` | `number` | `1` | Horizontal text scaling. |
| `lineHeightFactor` | `number` | `1.15` | Line spacing as a multiple of the font size. |
| `maxWidth` | `number` | `0` | Wraps text between words to this width, in document units. `0` disables wrapping; `\n` always starts a new line. |

`TextAlignment`, `TextBaseline`, `RotationDirection` and `PageBreak` are also exported as enums with the same string values.

#### Shapes and colors

`style` is `'S'` (stroke, default), `'F'` (fill), `'DF'` or `'FD'` (fill and stroke).

| Method | Returns | Description |
| --- | --- | --- |
| `rect(x, y, width, height, style?)` | `this` | Draws a rectangle with its top-left corner at `x`, `y`. |
| `roundedRect(x, y, width, height, rx, ry, style?)` | `this` | Same, with rounded corners. |
| `circle(x, y, r, style?)` | `this` | Draws a circle centered on `x`, `y`. |
| `ellipse(x, y, rx, ry, style?)` | `this` | Draws an ellipse centered on `x`, `y`. |
| `setDrawColor(r, g, b, a = 255)` | `this` | Stroke color, 0–255. |
| `setFillColor(r, g, b, a = 255)` | `this` | Fill color, 0–255. |
| `setLineWidth(value: number)` | `this` | Stroke width. |

#### Images

| Method | Returns | Description |
| --- | --- | --- |
| `addImage(image, x, y, width?, height?)` | `this` | Draws an image. `image` is a `PdfImage`, an `ImageSource`, an `Image` view (its loaded image is used), a `UIImage` / `android.graphics.Bitmap`, or a `Uint8Array` of encoded image bytes. The image's top-left corner is at `x`, `y`; omit `width` / `height` to use the image's size. |
| `addImage(data: string, mime: string, x, y, width?, height?)` | `this` | Draws a base64 image (a `data:` URL prefix is allowed). `mime` is `'PNG'`, `'JPG'` or `'JPEG'` (case-insensitive), plus `'WEBP'` on Android. |

When the same image is drawn many times (for example in table cells), decode it once with `PdfImage` and reuse it.

### PdfImage

A decoded image that can be drawn repeatedly without re-decoding.

| Member | Returns | Description |
| --- | --- | --- |
| `PdfImage.from(source)` | `PdfImage \| null` | Decodes synchronously. `source` is an `ImageSource`, `UIImage` / `android.graphics.Bitmap`, or an `ArrayBuffer` / `Uint8Array` of encoded bytes (PNG, JPEG). |
| `PdfImage.from(source: Uint8Array, width: number, height: number)` | `PdfImage \| null` | Creates an image from raw RGBA pixels. |
| `PdfImage.fromAsync(source, width?, height?)` | `Promise<PdfImage>` | Same as `from`, decoded off the main thread. Rejects if the image can't be created. |
| `width` | `number` | Image width in pixels. |
| `height` | `number` | Image height in pixels. |

### Tables

```ts
table(options?: TableOptions): { x: number; y: number }
```

Draws a table at the current position, adding pages as needed. Returns the table's starting `x` and the `y` position just below it, so you can continue drawing underneath.

#### TableOptions

| Option | Type | Description |
| --- | --- | --- |
| `head` | `TableCellOrString[][]` | Header rows. |
| `body` | `TableCellOrString[][]` | Body rows. |
| `foot` | `TableCellOrString[][]` | Footer rows. |
| `columns` | `{ header?: string; dataKey?: string }[]` | Column definitions. |
| `theme` | `'striped' \| 'grid' \| 'plain'` | Built-in look. `'Plain'` is accepted as an alias of `'plain'`. |
| `styles` | `StyleDef` | Styles for all cells. |
| `alternateRowsStyles` | `StyleDef` | Styles for every other body row. |
| `headStyles` | `StyleDef` | Styles for header cells. |
| `bodyStyles` | `StyleDef` | Styles for body cells. |
| `footStyles` | `StyleDef` | Styles for footer cells. |
| `columnStyles` | `Record<string \| number, StyleDef>` | Per-column styles keyed by column index or `dataKey`. |
| `startX` / `startY` | `number` | Top-left position of the table. |
| `position` | `[number, number]` | Same as `startX` / `startY`. |
| `margin` | `number \| [all] \| [vertical, horizontal] \| [top, horizontal, bottom] \| [top, right, bottom, left]` | Page margins used when the table flows across pages. |
| `pageBreak` | `'auto' \| 'avoid' \| 'always'` | `'auto'` splits the table across pages where needed, `'avoid'` starts it on a new page if it would fit there but not in the remaining space, `'always'` always starts it on a new page. |
| `showHead` | `'everyPage' \| 'firstPage' \| 'never'` | Where the header rows repeat. |
| `showFoot` | `'everyPage' \| 'lastPage' \| 'never'` | Where the footer rows repeat. |

A cell is either a string or a `TableCell`:

| Field | Type | Description |
| --- | --- | --- |
| `content` | `string` | Cell text. |
| `rowSpan` | `number` | Rows the cell spans. Default `1`. |
| `colSpan` | `number` | Columns the cell spans. Default `1`. |
| `style` | `StyleDef` | Styles for this cell. |

#### StyleDef

Colors are a gray level (`0`–`255`), `[r, g, b]` or `[r, g, b, a]`.

| Field | Type | Description |
| --- | --- | --- |
| `font` | `'helvetica' \| 'times' \| 'courier'` | Font family. |
| `fontStyle` | `'normal' \| 'bold' \| 'italic' \| 'bolditalic'` | Font style. |
| `fontSize` | `number` | Font size in points. |
| `textColor` | `Color` | Text color. |
| `fillColor` | `Color` | Cell background. |
| `lineColor` | `Color` | Border color. |
| `lineWidth` | `number` | Border width. |
| `overflow` | `'linebreak' \| 'ellipsize' \| 'visible' \| 'hidden'` | How text that doesn't fit is handled. |
| `cellWidth` | `'auto' \| 'wrap' \| number` | Column width strategy or fixed width. |
| `minCellWidth` | `number` | Minimum cell width. |
| `minCellHeight` | `number` | Minimum cell height. |
| `horizontalAlign` | `'left' \| 'center' \| 'right'` | Horizontal text alignment. |
| `verticalAlign` | `'top' \| 'middle' \| 'bottom'` | Vertical text alignment. |
| `cellPadding` | `number \| [all] \| [vertical, horizontal] \| [top, horizontal, bottom] \| [top, right, bottom, left]` | Inner padding. |

#### HookData

Passed to `willDrawPage` / `didDrawPage`.

| Property | Type | Description |
| --- | --- | --- |
| `index` | `number` | Page index. |
| `x` | `number` | Current drawing x position on the page. |
| `y` | `number` | Current drawing y position on the page. |

#### CellHookData

Extends `HookData`; passed to `willDrawCell` / `didDrawCell`. `x` and `y` are the cell's top-left corner.

| Property | Type | Description |
| --- | --- | --- |
| `content` | `string` | Cell text. Writable in `willDrawCell`. |
| `section` | `'head' \| 'body' \| 'foot'` | Section the cell belongs to. |
| `rowIndex` | `number` | Row index within the section. |
| `columnIndex` | `number` | Column index. |
| `rowSpan` / `colSpan` | `number` | Span of the cell. |
| `width` / `height` | `number` | Cell size. |
| `lineCount` | `number` | Number of text lines in the cell. |

```ts
doc.didDrawCell = (cell) => {
  if (cell.section === 'body' && cell.columnIndex === 2) {
    doc.addImage(image, cell.x + 2, cell.y + 2, 6, 6);
  }
};
doc.table({ head: [['Name', 'Role', 'Avatar']], body: rows });
```

### Saving

| Method | Returns | Description |
| --- | --- | --- |
| `save(path: string, options?: PDFSaveOptions)` | `Promise<void>` | Writes the PDF to an absolute file path in the background. Rejects with the native error message. |
| `saveSync(path: string, options?: PDFSaveOptions)` | `boolean` | Writes the PDF synchronously. Returns `false` and logs the error on failure. |
| `output(options?: PDFSaveOptions)` | `Promise<ArrayBuffer>` | The PDF bytes, produced in the background. |
| `outputSync(options?: PDFSaveOptions)` | `ArrayBuffer` | Same, synchronously. |
| `close()` | `void` | Releases the native document. Work already running finishes first; the document can't be used afterwards. |

`PDFSaveOptions`:

| Option | Type | Description |
| --- | --- | --- |
| `incremental` | `boolean` | Appends changes to the opened file instead of rewriting it. |
| `encryption` | `{ userPassword?, ownerPassword?, permissions?, algorithm? }` | Encrypts the output. `permissions` defaults to all; `algorithm` is `'aes256'` (default), `'aes128'` or `'rc4'`. |
| `removeSecurity` | `boolean` | Saves an opened encrypted file without its security. |

## Platform notes

- Four-value `margin` and `cellPadding` arrays use the CSS / jsPDF-AutoTable order, `[top, right, bottom, left]`.
- Assigning `PDFView.document` before the native view exists stores the document; it is displayed once the native view is created.
- `PDFDocument.search` sees unsaved edits on every platform. iOS searches the document itself. Android, Windows and Linux search a second instance opened from the same file or bytes while the document is unedited; once pages are drawn on, added, removed or rotated, Android searches the document itself and Windows and Linux search a snapshot of it. `PDFView.search` uses a second instance opened from the same source when there is one.
- `search` accepts any object with the `AbortSignal` shape (`aborted`, `addEventListener`, `removeEventListener`), which matters on runtimes without a global `AbortController`.
- PDF dates are read and written in UTC.
- Form fields are drawn through PDFium's form environment. They are rendered with their saved appearance; the view does not edit them.

## Windows and Linux

`PDFDocument` and `PDFView` work on Windows and Linux with the same API as on iOS and Android. Both run on the same PDFium core, loaded as a Node-API module (`pdf.node`) next to the PDFium library. No setup is required: the plugin copies `pdf.node` and the PDFium library for the app's architecture (x64 or arm64) into the build.

### Requirements

| Platform | Requirement |
| --- | --- |
| Linux | x64 or arm64, glibc 2.28 or newer, GTK 4.6 or newer (Ubuntu 22.04, Debian 12, Fedora 36, RHEL 9 and later). `pdf.node` links `libgtk-4.so.1` directly, so GTK 4 must be installed even if the app never creates a `PDFView`. |
| Windows | x64 or arm64, the WinUI runtime used by NativeScript for Windows. |

### Viewer

The viewer is drawn by the plugin rather than a system control. Pages are rendered as tiles on a background thread, and both tiles and previews live in memory-bounded caches. On Linux the view is a GTK 4 widget inside a `GtkScrolledWindow`. On Windows it is a `ScrollViewer` that presents frames through a `SurfaceImageSource`.

| Input | Action |
| --- | --- |
| Scroll, touch drag | Scrolls (when `scrollEnabled`); with `pagingEnabled`, snaps to the nearest page when scrolling ends |
| Ctrl + scroll, pinch | Zooms around the pointer (when `zoomEnabled`) |
| Click on a link | Emits `linkTap`; unless cancelled, it scrolls to the destination or opens the URL |
| Mouse drag | Selects text (when `textSelectionEnabled`) |
| Double-click | Selects a word |
| Touch double-tap | Zooms between the fit zoom and 2.5× (when `doubleTapZoomEnabled`) |
| Ctrl + A | Selects the text of the current page |
| Ctrl + C | Copies the selection to the clipboard (when `copyEnabled`) |
| Escape | Clears the selection |

### Differences

- `loadProgress` is not emitted while a URL `src` downloads. The file is downloaded to a temporary location with `Http.getFile` and then opened from disk.
- `loadFromBuffer` copies the buffer into native memory once and parses it off the UI thread. Nothing is written to disk.
