import { createRequire } from 'node:module';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));

/** Loads pdf.node from PDF_NODE, or target/node (build.sh macos). */
export function load() {
	const path = process.env.PDF_NODE ?? join(here, '..', 'target', 'node', 'pdf.node');
	if (!existsSync(path)) {
		throw new Error(`${path} not found: run ./build.sh macos or set PDF_NODE`);
	}
	return createRequire(import.meta.url)(path);
}
