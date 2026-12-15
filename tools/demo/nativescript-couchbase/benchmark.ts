import { Collection, CouchBase, MutableDocument, QueryBuilder } from '@triniwiz/nativescript-couchbase';

export interface CouchbaseBenchmarkOptions {
	count?: number;
	runs?: number;
	databaseName?: string;
	log?: (line: string) => void;
}

export interface CouchbaseBenchmarkResult {
	count: number;
	runs: number;
	timings: { [operation: string]: number[] };
	median: { [operation: string]: number };
}

const now: () => number = typeof performance !== 'undefined' && typeof performance.now === 'function' ? () => performance.now() : () => Date.now();

const COLLECTION = 'bench';

export function createBenchmarkData(i: number) {
	return {
		type: 'bench',
		index: i,
		name: 'User ' + i,
		email: 'user' + i + '@example.com',
		active: i % 2 === 0,
		score: i * 1.5 + 0.25,
		rank: i * 3,
		big: 9007199254740000 + i,
		ratio: 1 / (i + 3),
		nothing: null,
		createdAt: new Date(1700000000000 + i * 1000),
		tags: ['alpha', 'beta', 'gamma', 'tag' + (i % 10)],
		scores: [i, i + 1.5, i + 2, -i],
		flags: [true, false, i % 3 === 0],
		address: {
			street: i + ' Main St',
			city: 'Port of Spain',
			zip: '0000' + (i % 10),
			geo: { lat: 10.6 + i / 1000, lng: -61.5 - i / 1000 },
		},
		contacts: [
			{ kind: 'phone', value: '555-' + i },
			{ kind: 'email', value: 'alt' + i + '@example.com', primary: false },
		],
		meta: { version: 1, source: 'bench', nested: { deep: { level: 3, items: [1, 2, 3] } } },
		description: 'Lorem ipsum dolor sit amet, consectetur adipiscing elit ' + i,
		count: 0,
		updatedAt: null,
	};
}

function median(values: number[]) {
	const sorted = values.slice().sort((a, b) => a - b);
	const mid = sorted.length >> 1;
	return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

function freshCollection(db: CouchBase): Collection {
	try {
		db.deleteCollection(COLLECTION);
	} catch (e) {}
	return db.createCollection(COLLECTION);
}

function runOnce(db: CouchBase, count: number, record: (operation: string, ms: number) => void) {
	const collection = freshCollection(db);
	const ids = new Array<string>(count);
	const data = new Array<ReturnType<typeof createBenchmarkData>>(count);
	for (let i = 0; i < count; i++) {
		ids[i] = 'bench-' + i;
		data[i] = createBenchmarkData(i);
	}

	let start = now();
	const docs = new Array<MutableDocument>(count);
	for (let i = 0; i < count; i++) {
		const doc = new MutableDocument(ids[i]);
		const item = data[i];
		for (const key in item) {
			doc.setValue(key, item[key]);
		}
		docs[i] = doc;
	}
	record('build (id + setValue)', now() - start);

	start = now();
	for (let i = 0; i < count; i++) {
		new MutableDocument(data[i]);
	}
	record('build (object ctor)', now() - start);

	start = now();
	for (let i = 0; i < count; i++) {
		new MutableDocument(ids[i], data[i]);
	}
	record('build (id + data ctor)', now() - start);

	start = now();
	db.inBatch(() => {
		for (let i = 0; i < count; i++) {
			collection.save(docs[i]);
		}
	});
	record('save (inBatch)', now() - start);

	start = now();
	for (let i = 0; i < count; i++) {
		docs[i].toJSON();
	}
	record('MutableDocument.toJSON', now() - start);

	start = now();
	for (let i = 0; i < count; i++) {
		collection.getDocument(ids[i]).toJSON();
	}
	record('getDocument + toJSON', now() - start);

	start = now();
	for (let i = 0; i < count; i++) {
		const doc = collection.getDocument(ids[i]);
		doc.getString('name');
		doc.getDouble('score');
		doc.getLong('big');
		doc.getBoolean('active');
		doc.getValue('createdAt');
		doc.getValue('tags');
		doc.getValue('address');
		doc.getDictionary('address').getString('city');
		doc.getArray('contacts').getDictionary(0).getString('value');
	}
	record('getDocument + accessors', now() - start);

	const query = new QueryBuilder().setFrom(collection).build();

	start = now();
	const all = query.execute().allResults();
	for (let i = 0; i < all.length; i++) {
		all[i].toJSON();
	}
	record('query allResults + toJSON', now() - start);

	start = now();
	for (const result of query.execute()) {
		const keys = result.getKeys();
		for (let k = 0; k < keys.length; k++) {
			result.getValue(keys[k]);
		}
	}
	record('query iterate + getValue', now() - start);

	start = now();
	query.execute().toJSON();
	record('query ResultSet.toJSON', now() - start);

	start = now();
	db.inBatch(() => {
		for (let i = 0; i < count; i++) {
			const doc = collection.getDocument(ids[i]).toMutable();
			doc.setValue('count', i + 1);
			doc.setValue('address', { street: i + ' Second Ave', city: 'San Fernando', zip: '1111', geo: { lat: 10.2, lng: -61.4 } });
			doc.setValue('tags', ['updated', 'tag' + i]);
			doc.setDate('updatedAt', new Date(1700000000000 + i));
			collection.save(doc);
		}
	});
	record('update loop (inBatch)', now() - start);

	return collection;
}

export function runCouchbaseBenchmark(options: CouchbaseBenchmarkOptions = {}): CouchbaseBenchmarkResult {
	const count = options.count ?? 1000;
	const runs = options.runs ?? 3;
	const log = options.log ?? ((line: string) => console.log(line));
	const db = new CouchBase(options.databaseName ?? 'cb-bench');
	const timings: { [operation: string]: number[] } = {};

	runOnce(db, Math.min(100, count), () => {});

	for (let run = 0; run < runs; run++) {
		runOnce(db, count, (operation, ms) => {
			(timings[operation] ??= []).push(ms);
		});
	}

	const collection = db.getCollection(COLLECTION);
	log('CBBENCH sample document ' + JSON.stringify(collection.getDocument('bench-7').toJSON()));
	log('CBBENCH sample result ' + JSON.stringify(new QueryBuilder().setFrom(collection).setLimit(1).build().execute().allResults()[0].toJSON()));

	const medians: { [operation: string]: number } = {};
	for (const operation in timings) {
		medians[operation] = median(timings[operation]);
		log(`CBBENCH ${operation}: ${medians[operation].toFixed(1)} ms (median of ${runs}, ${count} docs)`);
	}

	db.deleteCollection(COLLECTION);
	db.close();
	return { count, runs, timings, median: medians };
}
