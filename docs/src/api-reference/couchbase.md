---
title: Couchbase Lite
description: Embedded Couchbase Lite document database for NativeScript, with collections, queries, blobs, change listeners and Sync Gateway replication.
---

# Couchbase Lite

<PluginHeader />

[Couchbase Lite](https://docs.couchbase.com/couchbase-lite/current/index.html) is an embedded NoSQL document database. It works standalone or syncs with [Sync Gateway](https://docs.couchbase.com/sync-gateway/current/index.html) and Couchbase Server. The plugin bundles Couchbase Lite 4.0.2 (`CouchbaseLite.xcframework`) on iOS and uses `com.couchbase.lite:couchbase-lite-android:4.0.0` on Android.

## Installation

```bash
npm install @triniwiz/nativescript-couchbase
```

**Android**: The plugin sets `minSdkVersion` 22 and Java 17 source/target compatibility, and adds the Couchbase Maven repository. No extra Gradle setup is needed. Couchbase Lite is initialized automatically when you open the first database.

**iOS**: The bundled framework requires iOS 15.0 or higher.

## Usage

### Open a database

Documents live in collections, collections live in scopes, and every database has a `_default` collection in the `_default` scope.

```ts
import { CouchBase, MutableDocument } from '@triniwiz/nativescript-couchbase';

const database = new CouchBase('my-database');
const collection = database.defaultCollection;

collection.save(new MutableDocument('triniwiz').setString('firstname', 'Osei').setString('lastname', 'Fortune'));

const person = collection.getDocument('triniwiz');
console.log(person.getString('firstname'));

collection.delete(person);
```

`new CouchBase(name)` opens the database, creating it if it does not exist.

### Collections and scopes

```ts
const people = database.createCollection('people');
const contacts = database.createCollection('people', 'contacts');

database.getCollection('people');
database.getCollection('people', 'contacts');
database.deleteCollection('people');

console.log(database.defaultScope.collections.map((c) => c.name));
console.log(contacts.scope.name, contacts.count);
```

### Documents

A `Document` is read-only. Call `toMutable()` to get a `MutableDocument`, change it, and save it back.

```ts
const doc = new MutableDocument('some-id')
  .setString('firstname', 'Osei')
  .setLong('visits', 3)
  .setDate('joined', new Date())
  .setBoolean('active', true);

collection.save(doc);
console.log(doc.id);

const updated = collection.getDocument('some-id').toMutable();
updated.setString('firstname', 'O');
collection.save(updated);

collection.setDocumentExpiration('some-id', new Date(Date.now() + 24 * 60 * 60 * 1000));
collection.purge('some-id');
```

Omit the ID for a generated one. You can also seed a document from a plain object; nested objects, arrays, dates, numbers, booleans and `null` are converted to their Couchbase types:

```ts
const order = new MutableDocument({
  customer: 'triniwiz',
  total: 42.5,
  placedAt: new Date(),
  items: [
    { sku: 'A-1', qty: 2 },
    { sku: 'B-7', qty: 1 },
  ],
});
collection.save(order);
```

Setters return the document, so they chain. `toJSON()` returns the whole document as a plain object.

Nested values are read back as `Dictionary` and `Array` objects. To build them explicitly, use `MutableDictionary` and `MutableArray`:

```ts
import { MutableArray, MutableDictionary } from '@triniwiz/nativescript-couchbase';

const tags = new MutableArray(['vip']).addString('beta');
const address = new MutableDictionary({ city: 'Port of Spain' }).setString('country', 'TT');

collection.save(new MutableDocument('customer-1').setString('name', 'Osei').setArray('tags', tags).setDictionary('address', address));

const stored = collection.getDocument('customer-1');
console.log(stored.getArray('tags').getString(0), stored.getDictionary('address').getString('city'));
```

### Blobs

```ts
import { knownFolders, path } from '@nativescript/core';
import { Blob } from '@triniwiz/nativescript-couchbase';

const blob = Blob.fromFile('image/png', path.join(knownFolders.documents().path, 'logo.png'));
collection.save(new MutableDocument('logo').setBlob('image', blob));

const image = collection.getDocument('logo').getBlob('image');
console.log(image.contentType, image.length, image.digest);
```

`Blob.fromFile` accepts `file://` URLs and absolute paths on both platforms, `~/` app-relative paths and `res://` resources (on iOS, `res://name.ext` or `res://name` with the extension derived from `mimeType`). Android also accepts `content:` URIs. It returns `null` for anything else. `Blob.fromBytes` takes the platform's byte type: `NSData` on iOS, `byte[]` on Android.

### Queries

```ts
import { QueryBuilder, QueryLogicalOperator, QueryMeta } from '@triniwiz/nativescript-couchbase';

const query = new QueryBuilder()
  .setSelect([QueryMeta.ALL, QueryMeta.ID])
  .setFrom(collection)
  .setWhere([
    { property: 'lastname', comparison: 'equalTo', value: 'Fortune' },
    { logical: QueryLogicalOperator.AND, property: 'visits', comparison: 'greaterThan', value: 2 },
  ])
  .setOrder([{ property: 'firstname', direction: 'asc' }])
  .setLimit(20)
  .setOffset(0)
  .build();

for (const result of query.execute()) {
  const id = result.getString('id');
  const data = result.getDictionary(collection.name).toJSON();
  console.log(id, data);
}
```

`QueryMeta.ID` adds the document ID under the key `id`. `QueryMeta.ALL` adds the whole document as a dictionary keyed by the collection name. `setSelect` defaults to both.

`execute()` returns a `ResultSet`. Iterate it once with `for...of`, or call `allResults()` to get every row as an array (the array is cached on the result set). `for await...of` reads each row off the JavaScript thread:

```ts
for await (const result of query.execute()) {
  console.log(result.getString('id'));
}
```

You can also write the query in SQL++:

```ts
const sqlQuery = database.createQuery('SELECT META().id, firstname FROM _default WHERE visits > 2');
const rows = sqlQuery.execute().allResults().map((r) => r.toJSON());
```

### Listening for changes

```ts
const collectionListener = collection.addChangeListener((collection, documentIDs) => {
  for (const id of documentIDs) {
    console.log(id, collection.getDocument(id)?.toJSON());
  }
});

const documentListener = collection.addDocumentChangeListener('triniwiz', (id, collection) => {
  console.log(collection.getDocument(id)?.toJSON());
});

const queryListener = query.addChangeListener((query, results, error) => {
  if (error) {
    console.error(error);
    return;
  }
  console.log(results.allResults().length);
});

collectionListener.remove();
documentListener.remove();
queryListener.remove();
```

::: tip
Listener callbacks are delivered from a background dispatch queue (iOS) or executor (Android). Use `Utils.executeOnMainThread` from `@nativescript/core` before touching UI.
:::

### Indexes

```ts
import { FullTextIndexConfiguration, ValueIndexConfiguration } from '@triniwiz/nativescript-couchbase';

collection.createIndex('by-name', new ValueIndexConfiguration(['lastname', 'firstname']));
collection.createIndex('search', new FullTextIndexConfiguration(['bio']).setLanguage('en').ignoreAccents(true));

console.log([...collection.indexes]);
collection.deleteIndex('by-name');
```

### Batch writes

`inBatch` runs a group of operations as a single commit, which is much faster for bulk writes.

```ts
const people = [
  { id: 'p1', firstname: 'Osei' },
  { id: 'p2', firstname: 'Asha' },
];

database.inBatch(() => {
  for (const person of people) {
    collection.save(new MutableDocument(person.id).setString('firstname', person.firstname));
  }
});
```

### Replication

A `Replicator` is built from a `ReplicatorConfiguration`, which holds plain values.

```ts
import { Replicator, ReplicatorConfiguration } from '@triniwiz/nativescript-couchbase';

const config = new ReplicatorConfiguration('wss://sync.example.com:4984/my-database', 'both');
config.collections = [collection];
config.continuous = true;
config.username = 'user';
config.password = 'password';
config.channels = new Map([[collection, ['channel-a']]]);

const replicator = new Replicator(config);
replicator.start();

console.log(replicator.isRunning());

replicator.stop();
```

## API

### CouchBase

| Member | Returns | Description |
| --- | --- | --- |
| `new CouchBase(name: string)` | | Opens, or creates, a database. |
| `defaultCollection` | `Collection` | The `_default` collection. |
| `defaultScope` | `Scope` | The `_default` scope. |
| `createCollection(name: string, scope?: string)` | `Collection` | Creates a collection in the default scope, or in `scope`. Returns the existing collection if it already exists. |
| `getCollection(name: string, scope?: string)` | `Collection \| null` | Gets an existing collection. |
| `deleteCollection(name: string, scope?: string)` | `void` | Deletes a collection and its documents. |
| `createQuery(query: string)` | `Query` | Builds a query from a SQL++ string. |
| `inBatch(batch: () => void)` | `void` | Runs `batch` as a single commit. |
| `close()` | `void` | Closes the database. |
| `destroyDatabase()` | `void` | Closes and deletes the database from disk. |
| `native` | `CBLDatabase` / `com.couchbase.lite.Database` | Native database. |

### Collection

| Member | Returns | Description |
| --- | --- | --- |
| `name` | `string` | Collection name. |
| `scope` | `Scope` | The scope the collection belongs to. |
| `count` | `number` | Number of documents. |
| `save(document: MutableDocument, concurrencyMode?: ConcurrencyMode)` | `void` | Saves a document. Defaults to `LastWriteWins`. |
| `delete(document: Document, concurrencyMode?: ConcurrencyMode)` | `boolean` | Deletes a document. The deletion is replicated. |
| `purge(documentOrId: string \| Document)` | `void` | Removes a document locally without replicating the deletion. |
| `getDocument(documentId: string)` | `Document \| null` | Gets a document by ID. |
| `getDocumentExpiration(id: string)` | `Date \| null` | Gets a document's expiration date. |
| `setDocumentExpiration(id: string, date: Date)` | `void` | Sets a document's expiration date. |
| `addChangeListener(callback: (collection: Collection, documentIDs: string[]) => void)` | `Listener` | Called with the IDs of changed documents. |
| `addDocumentChangeListener(id: string, callback: (id: string, collection: Collection) => void)` | `Listener` | Called when one document changes. |
| `createIndex(name: string, index: Index)` | `void` | Creates a `ValueIndexConfiguration` or `FullTextIndexConfiguration` index. |
| `deleteIndex(name: string)` | `void` | Deletes an index. |
| `indexes` | `Set<string>` | Names of the collection's indexes. |
| `close()` | `void` | Closes the collection (Android). No-op on iOS. |
| `native` | `CBLCollection` / `com.couchbase.lite.Collection` | Native collection. |

Methods that fail in the native SDK (for example a save conflict with `FailOnConflict`) throw.

### Scope

| Member | Returns | Description |
| --- | --- | --- |
| `name` | `string` | Scope name. |
| `collections` | `Collection[]` | Collections in the scope. |
| `getCollection(name: string)` | `Collection \| null` | Gets a collection in this scope. |
| `native` | `CBLScope` / `com.couchbase.lite.Scope` | Native scope. |

### Document

Read-only. Returned by `Collection.getDocument`.

| Member | Returns | Description |
| --- | --- | --- |
| `id` | `string` | Document ID. |
| `getKeys()` | `string[]` | Top-level property names. |
| `getString(key)` | `string` | |
| `getBoolean(key)` | `boolean` | |
| `getLong(key)` | `number` | |
| `getFloat(key)` | `number` | |
| `getDouble(key)` | `number` | |
| `getArray(key)` | `Array` | |
| `getDictionary(key)` | `Dictionary` | |
| `getBlob(key)` | `Blob` | |
| `getValue(key)` | `ValueType` | The value with its natural type. Arrays and dictionaries come back as `Array` / `Dictionary`. |
| `toMutable()` | `MutableDocument` | An editable copy. |
| `toJSON()` | `object` | The document as a plain object. |
| `native` | `CBLDocument` / `com.couchbase.lite.Document` | Native document. |


### MutableDocument

Extends `Document`. Every setter returns the document.

```ts
new MutableDocument(id?: string | ObjectType)
```

| Method | Description |
| --- | --- |
| `setString(key, value: string)` | |
| `setBoolean(key, value: boolean)` | |
| `setLong(key, value: number)` | 64-bit integer. |
| `setFloat(key, value: number)` | |
| `setDouble(key, value: number)` | |
| `setDate(key, value: Date)` | |
| `setArray(key, value: Array)` | Takes an `Array` or `MutableArray`. |
| `setDictionary(key, value: Dictionary)` | Takes a `Dictionary` or `MutableDictionary`. |
| `setBlob(key, value: Blob)` | |
| `setValue(key, value: ValueType)` | Any supported value: primitives, `null`, `Date`, plain objects and arrays, or `Array` / `Dictionary` / `Blob` instances. |

### Dictionary

Read-only nested object. Returned by `getDictionary`.

| Member | Returns |
| --- | --- |
| `getKeys()` | `string[]` |
| `contains(key)` | `boolean` |
| `count` | `number` |
| `isEmpty()` | `boolean` |
| `getString(key)`, `getBoolean(key)`, `getInt(key)`, `getLong(key)`, `getFloat(key)`, `getDouble(key)`, `getNumber(key)`, `getDate(key)` | typed value |
| `getArray(key)`, `getDictionary(key)`, `getBlob(key)` | wrapped value |
| `getValue(key)` | `ValueType` |
| `toMutable()` | `MutableDictionary` |
| `toJSON()` | plain object |
| `native` | native dictionary |

### MutableDictionary

Extends `Dictionary`. Every setter returns the dictionary.

```ts
new MutableDictionary(value?: ObjectType)
```

`setString`, `setBoolean`, `setInt`, `setLong`, `setFloat`, `setDouble`, `setDate`, `setArray`, `setDictionary`, `setBlob`, `setValue(key, value)` and `remove(key)`. `setJSON(object)` and `setData(map: Map<string, ValueType>)` set several keys at once.

### Array

Read-only nested array. Returned by `getArray`. Getters take an index: `getString(i)`, `getBoolean(i)`, `getInt(i)`, `getLong(i)`, `getFloat(i)`, `getDouble(i)`, `getDate(i)`, `getArray(i)`, `getDictionary(i)`, `getBlob(i)`, `getValue(i)`. Also `count`, `toMutable()`, `toJSON()` and `native`.

### MutableArray

Extends `Array`. Every method returns the array.

```ts
new MutableArray(value?: ValueType[])
```

The initial items are converted the same way as document values. `setData(values: ValueType[])` replaces the whole contents.

For each of `String`, `Boolean`, `Int`, `Long`, `Float`, `Double`, `Date`, `Array`, `Dictionary`, `Blob` and `Value` there is an `add<Type>(value)`, `insert<Type>(index, value)` and `set<Type>(index, value)` method, for example `addString('a')`, `insertDate(0, new Date())`, `setDictionary(2, dict)`. `remove(index)` removes an item.

The `Value` variants accept the same values as `MutableDocument.setValue`.

### Blob

| Member | Returns | Description |
| --- | --- | --- |
| `Blob.fromFile(mimeType: string, file: string)` | `Blob \| null` | Creates a blob from a file (see [Blobs](#blobs)). |
| `Blob.fromBytes(mimeType: string, content: NSData \| byte[])` | `Blob \| null` | Creates a blob from bytes. Returns `null` on failure. |
| `Blob.fromNative(blob)` | `Blob \| null` | Wraps a native blob. |
| `content` | `NSData` / `byte[]` | The content. |
| `contentStream` | `Stream \| null` | A stream over the content. |
| `contentType` | `string` | MIME type. |
| `length` | `number` | Size in bytes. |
| `digest` | `string` | Content digest. |
| `properties` | `Map<string, any>` | Blob metadata. |
| `toJSON()` | `object` | The blob's JSON metadata. |
| `native` | `CBLBlob` / `com.couchbase.lite.Blob` | Native blob. Also available as `ios` / `android`. |

### Stream

Wraps the blob's native input stream: `native` is an `NSInputStream` on iOS and a `java.io.InputStream` on Android (also exposed as `ios` / `android`).

### QueryBuilder

| Method | Description |
| --- | --- |
| `setSelect(select: string[])` | Property names to return, plus `QueryMeta.ALL` and `QueryMeta.ID`. Defaults to `[QueryMeta.ALL, QueryMeta.ID]`. |
| `setFrom(collection: Collection)` | The collection to query. Required. |
| `setWhere(where: QueryWhereItem[])` | Filter conditions, combined left to right. |
| `setGroupBy(groupBy: string[])` | Properties to group by. |
| `setOrder(order: QueryOrderItem[])` | Sort order. |
| `setLimit(limit: number)` | Maximum number of rows. |
| `setOffset(offset: number)` | Rows to skip. Only applied together with `setLimit`. |
| `build()` | Returns a `Query`. Throws `from: Collection not set` without `setFrom`. |

All `set*` methods return the builder.

### QueryWhereItem

| Property | Type | Description |
| --- | --- | --- |
| `property` | `string` | Document property, using dot notation for nested values. |
| `comparison` | `QueryComparisonOperator` | Operator. |
| `value` | `any` | Value to compare against. `between` takes `[low, high]`; `in` takes an array. |
| `logical` | `QueryLogicalOperator` | How this item joins the previous one. Leave it off the first item and set it on every following item. |

`QueryComparisonOperator` is one of: `equalTo`, `notEqualTo`, `greaterThan`, `greaterThanOrEqualTo`, `lessThan`, `lessThanOrEqualTo`, `between`, `in`, `is`, `isNot`, `like`, `regex`, `contains`, `collate`, `isValued` (alias `notNullOrMissing`), `isNotValued` (alias `isNullOrMissing`), and the arithmetic operators `add`, `subtract`, `multiply`, `divide`, `modulo`.

- `like` compares the lowercased property, so write the pattern in lowercase (`'%osei%'`).
- `contains` checks whether an array property contains `value`.

### QueryOrderItem

| Property | Type |
| --- | --- |
| `property` | `string` |
| `direction` | `'asc' \| 'desc'` |

### Query

| Member | Returns | Description |
| --- | --- | --- |
| `execute()` | `ResultSet` | Runs the query. |
| `addChangeListener(callback: (query: Query, results: ResultSet, error: any) => void)` | `Listener` | Runs the query and calls back whenever its results change. |
| `native` | `CBLQuery` / `com.couchbase.lite.Query` | Native query. |

### ResultSet

| Member | Returns | Description |
| --- | --- | --- |
| `[Symbol.iterator]` | `Iterator<Result>` | Iterates the rows. A result set can be iterated once. |
| `[Symbol.asyncIterator]` | `AsyncIterator<Result>` | Iterates the rows, fetching each one on a background queue. |
| `allResults()` | `Result[]` | Every row. |
| `native` | | Native result set. |

### Result

Getters take a key or a column index: `getString`, `getBoolean`, `getInt`, `getLong`, `getFloat`, `getDouble`, `getDate`, `getArray`, `getDictionary`, `getBlob`, `getValue`. Also `getKeys()`, `count`, `toJSON()` and `native`.

### Listener

| Method | Description |
| --- | --- |
| `remove()` | Stops the listener. |

### Indexes

| Class | Description |
| --- | --- |
| `new ValueIndexConfiguration(expressions: string[])` | A value index over the given properties. |
| `new FullTextIndexConfiguration(expressions: string[])` | A full-text index. `setLanguage(language)`, `getLanguage()`, `ignoreAccents(ignore)` and `isIgnoringAccents()` configure it; the setters return the configuration. |

### Replicator

| Member | Returns | Description |
| --- | --- | --- |
| `new Replicator(config: ReplicatorConfiguration)` | | Builds a replicator. |
| `start()` | `void` | Starts replicating. |
| `stop()` | `void` | Stops replicating. |
| `isRunning()` | `boolean` | Whether the replicator is busy transferring data. |
| `native` | `CBLReplicator` / `com.couchbase.lite.Replicator` | Native replicator. |

### ReplicatorConfiguration

```ts
new ReplicatorConfiguration(remoteUrl: string, direction?: 'push' | 'pull' | 'both')
```

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| `remoteUrl` | `string` | | Sync Gateway endpoint (`ws://` or `wss://`). |
| `direction` | `'push' \| 'pull' \| 'both'` | `'both'` | Replication direction. |
| `continuous` | `boolean` | `false` | Keep replicating instead of stopping when caught up. |
| `collections` | `Collection[]` | `[]` | Collections to replicate. |
| `channels` | `Map<Collection, string[]>` | empty | Sync Gateway channels to pull, per collection. |
| `username` / `password` | `string` | `null` | Basic authentication. |
| `sessionId` / `cookieName` | `string` | `null` | Session authentication. Takes precedence over basic authentication. |
| `headers` | `Map<string, string>` | empty | Extra request headers. |
| `autoPurge` | `boolean` | `true` | Purge documents when the user loses access to them. |
| `networkInterface` | `string` | `null` | iOS only. Network interface to use. |

### Enums

#### ConcurrencyMode

| Member | Value | Description |
| --- | --- | --- |
| `LastWriteWins` | `0` | The save or delete always succeeds; the latest write wins. Default. |
| `FailOnConflict` | `1` | Throws if the document changed since it was read. |

```ts
import { ConcurrencyMode } from '@triniwiz/nativescript-couchbase';

collection.save(doc, ConcurrencyMode.FailOnConflict);
```

#### QueryMeta

| Member | Value |
| --- | --- |
| `ALL` | `'COUCHBASE_ALL'` |
| `ID` | `'COUCHBASE_ID'` |

#### QueryLogicalOperator

| Member | Value |
| --- | --- |
| `AND` | `'and'` |
| `OR` | `'or'` |

#### QueryArrayOperator

| Member | Value |
| --- | --- |
| `CONTAINS` | `'contains'` |

### Types

```ts
type ValueType = string | number | boolean | null | Blob | Dictionary | Array | { [key: string]: ValueType } | ValueType[];

type ObjectType = { [key: string]: ValueType };
```

## Platform notes

| Feature | Note |
| --- | --- |
| `ReplicatorConfiguration.networkInterface` | iOS only; ignored on Android. |
| `Blob.fromFile` with a `content:` URI | Android only. |
| `Blob.fromFile` with `res://` | iOS looks the file up in the main bundle, using the name's extension or one derived from `mimeType`, and returns `null` if it is missing. Android opens it from the app's `assets`. |
| `Collection.close()` | No-op on iOS. |
| `destroyDatabase()` | Android logs and swallows errors; iOS throws. |
| Numbers | When converting plain values, integers are stored as 32-bit or 64-bit integers depending on size, and numbers with decimals as doubles. |
| Replication status | The `Replicator` exposes no status or change listener. Use `replicator.native` to reach the native API. |
