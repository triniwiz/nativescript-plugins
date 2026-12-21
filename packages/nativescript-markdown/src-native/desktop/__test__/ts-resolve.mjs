import { registerHooks } from 'node:module';

/** Lets the package's TypeScript sources import each other without extensions, as bundlers do. */
registerHooks({
	resolve(specifier, context, next) {
		try {
			return next(specifier, context);
		} catch (e) {
			if (specifier.startsWith('.') && !/\.[cm]?[jt]s$/.test(specifier)) return next(`${specifier}.ts`, context);
			throw e;
		}
	},
});
