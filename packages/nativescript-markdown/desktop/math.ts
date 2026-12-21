import { Layout, MathPaint, MathVerb } from '../schema';
import type { NativeMarkdown } from './ops';

export interface MathItem {
	/** SVG/XAML path data at `scale` pixels per em. */
	d: string;
	/** ARGB; 0 draws in the text color. */
	color: number;
	/** Stroke width in pixels; 0 fills. */
	stroke: number;
}

/** TeX laid out as paths, sized in pixels; `height` is baseline to top. */
export interface MathPaths {
	width: number;
	height: number;
	depth: number;
	items: MathItem[];
}

const cache = new Map<string, ArrayBuffer | null>();

function layout(native: NativeMarkdown, tex: string, display: boolean): ArrayBuffer | null {
	const key = (display ? 'd' : 'i') + tex;
	let b = cache.get(key);
	if (b === undefined) {
		if (cache.size > 512) cache.clear();
		b = native.math(tex, display);
		cache.set(key, b);
	}
	return b;
}

/** Null when the TeX doesn't parse. */
export function mathPaths(native: NativeMarkdown, tex: string, display: boolean, scale: number): MathPaths | null {
	const b = layout(native, tex, display);
	if (!b) return null;
	const v = new DataView(b);
	const bytes = new Uint8Array(b);
	const f = (at: number) => v.getFloat32(at, true);
	const u = (at: number) => v.getUint32(at, true);
	const n = (x: number) => (Math.round(x * scale * 100) / 100).toString();
	const items: MathItem[] = [];
	let at = Layout.math.SIZE;
	for (let i = u(Layout.math.ITEMS); i > 0; i--) {
		const verbs = u(at + Layout.math_item.VERBS);
		const points = u(at + Layout.math_item.POINTS);
		const vs = at + Layout.math_item.SIZE;
		let p = vs + Math.ceil(verbs / 4) * 4;
		const pt = () => {
			const s = n(f(p)) + ' ' + n(f(p + 4)) + ' ';
			p += 8;
			return s;
		};
		let d = '';
		for (let k = 0; k < verbs; k++) {
			switch (bytes[vs + k]) {
				case MathVerb.MOVE:
					d += 'M' + pt();
					break;
				case MathVerb.LINE:
					d += 'L' + pt();
					break;
				case MathVerb.QUAD:
					d += 'Q' + pt() + pt();
					break;
				case MathVerb.CUBIC:
					d += 'C' + pt() + pt() + pt();
					break;
				default:
					d += 'Z ';
			}
		}
		const stroke = u(at + Layout.math_item.KIND) === MathPaint.STROKE ? f(at + Layout.math_item.STROKE) * scale : 0;
		items.push({ d, color: u(at + Layout.math_item.COLOR), stroke });
		at = vs + Math.ceil(verbs / 4) * 4 + points * 8;
	}
	return { width: f(Layout.math.WIDTH) * scale, height: f(Layout.math.HEIGHT) * scale, depth: f(Layout.math.DEPTH) * scale, items };
}
