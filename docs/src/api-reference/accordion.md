---
title: Accordion
description: Expandable and collapsible sections, each with a header row and a list of child rows.
---

# Accordion

<PluginHeader />

A list of expandable sections. It is backed by `UITableView` on iOS and `ExpandableListView` on Android. Each entry in `items` renders as an item header row. When a section is expanded, it shows the entry's child collection, optionally framed by a section header and footer.

## Installation

```bash
npm install @triniwiz/nativescript-accordion
```

No platform setup is required.

## Usage

### Data

Each parent item holds its children in a property named by `childItems` (default `items`):

```ts
import { Observable } from '@nativescript/core';

export class AccordionViewModel extends Observable {
  selectedIndexes = [0];
  items = [
    {
      title: 'Fruits',
      headerText: 'Fresh',
      footerText: '2 items',
      items: [
        { text: 'Apple', image: 'https://picsum.photos/id/102/400/300' },
        { text: 'Banana', image: 'https://picsum.photos/id/103/400/300' },
      ],
    },
    {
      title: 'Vegetables',
      headerText: 'Seasonal',
      footerText: '1 item',
      items: [{ text: 'Carrot', image: 'https://picsum.photos/id/104/400/300' }],
    },
  ];
}
```

### XML

```xml
<Page xmlns="http://schemas.nativescript.org/tns.xsd"
      xmlns:accordion="@triniwiz/nativescript-accordion">
  <accordion:Accordion items="{{ items }}"
                       allowMultiple="true"
                       selectedIndexes="{{ selectedIndexes }}"
                       itemHeaderTap="{{ onItemHeaderTap }}"
                       itemContentTap="{{ onItemContentTap }}">
    <accordion:Accordion.itemHeaderTemplate>
      <GridLayout columns="*, auto" padding="12">
        <Label text="{{ title }}" />
        <Label col="1" text="+" />
      </GridLayout>
    </accordion:Accordion.itemHeaderTemplate>

    <accordion:Accordion.headerTemplate>
      <Label text="{{ headerText }}" backgroundColor="#e0f2f1" />
    </accordion:Accordion.headerTemplate>

    <accordion:Accordion.itemContentTemplate>
      <StackLayout>
        <Image src="{{ image }}" height="120" />
        <Label text="{{ text }}" />
      </StackLayout>
    </accordion:Accordion.itemContentTemplate>

    <accordion:Accordion.footerTemplate>
      <Label text="{{ footerText }}" backgroundColor="#fff8e1" />
    </accordion:Accordion.footerTemplate>
  </accordion:Accordion>
</Page>
```

`headerTemplate` and `footerTemplate` are optional. They are bound to the parent item.

### Multiple templates

Each of the four template slots has a plural `...Templates` property and a matching selector. Selector strings are binding expressions evaluated against the item: `$index` is available in all of them, and the content selector also gets `$parentIndex`.

```xml
<accordion:Accordion items="{{ items }}"
                     childItems="children"
                     itemHeaderTemplateSelector="$index % 2 === 0 ? 'even' : 'odd'"
                     itemContentTemplateSelector="$index % 2 === 0 ? 'even' : 'odd'">
  <accordion:Accordion.itemHeaderTemplates>
    <template key="even">
      <Label text="{{ title }}" backgroundColor="#eeeeee" />
    </template>
    <template key="odd">
      <Label text="{{ title }}" backgroundColor="#dddddd" />
    </template>
  </accordion:Accordion.itemHeaderTemplates>

  <accordion:Accordion.itemContentTemplates>
    <template key="even">
      <Label text="{{ text }}" />
    </template>
    <template key="odd">
      <Label text="{{ text }}" color="gray" />
    </template>
  </accordion:Accordion.itemContentTemplates>
</accordion:Accordion>
```

### Frameworks

The Angular and Vue bindings identify templates by name: `header`, `title` (item header), `content` (child row) and `footer`. For multiple templates, use names with a matching prefix, for example `title-odd` and `title-even`.

::: code-group

```ts [Angular module]
import { NgModule, NO_ERRORS_SCHEMA } from '@angular/core';
import { NativeScriptCommonModule } from '@nativescript/angular';
import { AccordionModule } from '@triniwiz/nativescript-accordion/angular';
import { MenuComponent } from './menu.component';

@NgModule({
  imports: [NativeScriptCommonModule, AccordionModule],
  declarations: [MenuComponent],
  schemas: [NO_ERRORS_SCHEMA],
})
export class MenuModule {}
```

```html [Angular template]
<Accordion [items]="items" allowMultiple="true" [selectedIndexes]="selectedIndexes">
  <ng-template acTemplateKey="header" let-item="item">
    <Label [text]="item.headerText"></Label>
  </ng-template>

  <ng-template acTemplateKey="title" let-item="item" let-i="index">
    <Label [text]="i + '. ' + item.title"></Label>
  </ng-template>

  <ng-template acTemplateKey="content" let-item="item" let-parent="parentIndex">
    <Label [text]="item.text"></Label>
  </ng-template>

  <ng-template acTemplateKey="footer" let-item="item">
    <Label [text]="item.footerText"></Label>
  </ng-template>
</Accordion>
```

```ts [Vue 2]
import Vue from 'nativescript-vue';
import Accordion from '@triniwiz/nativescript-accordion/vue';

Vue.use(Accordion);
```

```html [Vue 2 template]
<Accordion for="item of items" allowMultiple="true" v-model="selectedIndexes">
  <v-template name="header">
    <Label :text="item.headerText" />
  </v-template>

  <v-template name="title">
    <Label :text="item.title" />
  </v-template>

  <v-template name="content">
    <Label :text="item.text" />
  </v-template>

  <v-template name="footer">
    <Label :text="item.footerText" />
  </v-template>
</Accordion>
```

:::

In Angular, multi-template accordions also need the selector inputs (`[itemHeaderTemplateSelector]` and the others) to return the prefixed keys. In Vue, use `v-template` `if` conditions instead, for example `<v-template if="$odd" name="title-odd">`. Vue template scopes expose `item` (or the `for` alias), `$index`, `$even` and `$odd`, plus `$parentIndex` in `content` templates.

The Vue binding is a NativeScript-Vue 2 plugin: it registers an `Accordion` component (with `v-model` bound to `selectedIndexes`) and the raw `NativeAccordion` element. On NativeScript-Vue 3, register `Accordion` from `@triniwiz/nativescript-accordion` yourself, see [Registering a view yourself](/guide/frameworks#registering-a-view-yourself).

## API

### Accordion

Extends `ContainerView`. CSS type name: `Accordion`.

#### Properties

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `items` | `any[] \| ItemsSource \| ObservableArray` | — | Parent items. Changes to an `ObservableArray` trigger a refresh. |
| `childItems` | `string` | `'items'` | Name of the property on each parent item that holds its children. Observables are read with `get()`. |
| `selectedIndexes` | `number[]` | `[]` | Indexes of the expanded sections. Setting it expands the listed sections and collapses the rest. User expand and collapse actions write back to it. |
| `allowMultiple` | `boolean` | `false` | Allow more than one section to be open at a time. |
| `itemHeaderTemplate` / `itemHeaderTemplates` | `string \| Template` / `KeyedTemplate[]` | — | Section title row, bound to the parent item. |
| `itemContentTemplate` / `itemContentTemplates` | `string \| Template` / `KeyedTemplate[]` | — | Child row, bound to the child item. |
| `headerTemplate` / `headerTemplates` | `string \| Template` / `KeyedTemplate[]` | — | Optional row shown above the children of an expanded section, bound to the parent item. |
| `footerTemplate` / `footerTemplates` | `string \| Template` / `KeyedTemplate[]` | — | Optional row shown below the children of an expanded section, bound to the parent item. |
| `itemHeaderTemplateSelector` | `string \| (item, index, items) => string` | — | Selects an `itemHeaderTemplates` key. |
| `itemContentTemplateSelector` | `string \| (item, parentIndex, index, items) => string` | — | Selects an `itemContentTemplates` key. |
| `headerTemplateSelector` | `string \| (item, index, items) => string` | — | Selects a `headerTemplates` key. |
| `footerTemplateSelector` | `string \| (item, index, items) => string` | — | Selects a `footerTemplates` key. |
| `itemIdGenerator` | `(item, index, items) => number` | index | Stable IDs for sections. Android only. |
| `childIdGenerator` | `(item, index, childIndex, items) => number` | index | Stable IDs for child rows. Android only. |
| `itemHeaderRowHeight` | `Length` | `'auto'` | Fixed height for item header rows. |
| `itemContentRowHeight` | `Length` | `'auto'` | Fixed height for child rows. |
| `headerRowHeight` | `Length` | `'auto'` | Fixed height for header rows. |
| `footerRowHeight` | `Length` | `'auto'` | Fixed height for footer rows. |
| `iosEstimatedItemHeaderRowHeight` | `Length` | `44` | Estimated item header height for self-sizing. iOS only. |
| `iosEstimatedItemContentRowHeight` | `Length` | `44` | Estimated child row height. iOS only. |
| `iosEstimatedHeaderRowHeight` | `Length` | `44` | Estimated header row height. iOS only. |
| `iosEstimatedFooterRowHeight` | `Length` | `44` | Estimated footer row height. iOS only. |
| `separatorColor` | `Color \| string` | transparent | Row separator colour, also available as the CSS property `separator-color`. Read when the native view is created. |
| `ios` | `UITableView` | | Read-only. Native view (iOS). |
| `android` | `android.widget.ExpandableListView` | | Read-only. Native view (Android). |

#### Methods

| Method | Returns | Description |
| --- | --- | --- |
| `expandItem(index: number)` | `void` | Expand a section. If `allowMultiple` is off, the open section collapses. |
| `collapseItem(index: number)` | `void` | Collapse a section. |
| `expandAll()` | `void` | Expand every section. On iOS with `allowMultiple` off, only the last section opens. |
| `collapseAll()` | `void` | Collapse every section. |
| `itemIsExpanded(index: number)` | `boolean` | Whether a section is open. |
| `refresh()` | `void` | Reload all rows. |
| `scrollToIndex(index: number)` | `void` | Scroll a section to the top. iOS only. |
| `eachChildView(callback: (child: View) => boolean)` | `void` | Iterate the realized row views. |

#### Events

| Event | Data | Description |
| --- | --- | --- |
| `itemHeaderTap` | `data`, `index` (also as `parentIndex`), `ios`, `android` | A section title row was tapped. The section toggles after the event. |
| `itemContentTap` | `data`, `index`, `childIndex`, `ios`, `android` | A child row was tapped. Header and footer rows don't raise it. |
| `itemExpanded` | `args.object.value`: section index | A section opened. |
| `itemCollapsed` | `args.object.value`: section index | A section closed. |
| `selectedIndexesChange` | `PropertyChangeData` (`value`, `oldValue`), plus the same arrays as `newIndex` / `oldIndex` | `selectedIndexes` changed. |
| `itemHeaderLoading` | `index`, `view` | An item header row is being bound. Replace `args.view` to supply your own view. |
| `itemContentLoading` | `index`, `childIndex`, `view` | A child row is being bound. |
| `headerLoading` | `index`, `view` | A header row is being bound. |
| `footerLoading` | `index`, `view` | A footer row is being bound. |
| `loadMoreItems` | `EventData` | The last section was displayed. |

The static event-name fields are `Accordion.itemHeaderTapEvent`, `itemContentTapEvent`, `itemHeaderLoadingEvent`, `itemContentLoadingEvent`, `headerLoadingEvent`, `footerLoadingEvent`, `loadMoreItemsEvent` and `selectedIndexesChangeEvent`.

### ItemsSource

```ts
interface ItemsSource {
  length: number;
  getItem(index: number): any;
}
```

## Platform notes

- `allowMultiple` is a plain accessor, not a view property, but both platforms compare it with `String(value) === 'true'`, so string values from XML work.
- `separatorColor` is only read when the native view is created. Changing it later has no effect.
- The row height properties work by fixing the height of the row view on Android, and by returning that height from the table view delegate on iOS.
