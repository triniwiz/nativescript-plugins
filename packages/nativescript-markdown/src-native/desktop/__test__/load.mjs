import { createRequire } from 'node:module';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));

/** Loads markdown.node from MARKDOWN_NODE, or target/node (build.sh macos|host). */
export function load() {
	const path = process.env.MARKDOWN_NODE ?? join(here, '..', 'target', 'node', 'markdown.node');
	if (!existsSync(path)) {
		throw new Error(`${path} not found: run ./build.sh macos or set MARKDOWN_NODE`);
	}
	return createRequire(import.meta.url)(path);
}
