import { inflateSync } from 'node:zlib';

/** A 612×792 page with a green text widget at [100 600 300 650] and a blue Square annotation at [100 400 200 500]. */
export function formFixture() {
	const objects = [];
	const reserve = () => objects.push('') && objects.length;
	const set = (id, body) => (objects[id - 1] = body);
	const add = (body) => {
		const id = reserve();
		set(id, body);
		return id;
	};
	const stream = (dict, data) => add(`<< ${dict} /Length ${data.length} >>\nstream\n${data}\nendstream`);
	const catalog = reserve();
	const pages = reserve();
	const page = reserve();
	const widget = reserve();
	const widgetAp = stream('/Type /XObject /Subtype /Form /BBox [0 0 200 50]', '0 1 0 rg 0 0 200 50 re f');
	const squareAp = stream('/Type /XObject /Subtype /Form /BBox [0 0 100 100]', '0 0 1 rg 0 0 100 100 re f');
	const square = add(`<< /Type /Annot /Subtype /Square /Rect [100 400 200 500] /F 4 /AP << /N ${squareAp} 0 R >> >>`);
	const contents = stream('', '');
	set(catalog, `<< /Type /Catalog /Pages ${pages} 0 R /AcroForm << /Fields [${widget} 0 R] >> >>`);
	set(pages, `<< /Type /Pages /Kids [${page} 0 R] /Count 1 >>`);
	set(page, `<< /Type /Page /Parent ${pages} 0 R /MediaBox [0 0 612 792] /Annots [${widget} 0 R ${square} 0 R] /Contents ${contents} 0 R >>`);
	set(widget, `<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (x) /Rect [100 600 300 650] /F 4 /P ${page} 0 R /AP << /N ${widgetAp} 0 R >> /DA (/Helv 12 Tf 0 g) >>`);
	let out = '%PDF-1.7\n';
	const offsets = [];
	objects.forEach((body, i) => {
		offsets.push(out.length);
		out += `${i + 1} 0 obj\n${body}\nendobj\n`;
	});
	const xref = out.length;
	out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
	for (const offset of offsets) out += `${String(offset).padStart(10, '0')} 00000 n \n`;
	out += `trailer\n<< /Size ${objects.length + 1} /Root ${catalog} 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
	return new Uint8Array(Buffer.from(out, 'latin1'));
}

/** Pixels that are pure green, and pure blue in either RGBA or BGRA order. */
export function layerPixels(data) {
	let green = 0;
	let blue = 0;
	for (let i = 0; i + 3 < data.length; i += 4) {
		const a = data[i];
		const g = data[i + 1];
		const c = data[i + 2];
		if (g > 200 && a < 60 && c < 60) green++;
		else if (g < 60 && ((a > 200 && c < 60) || (a < 60 && c > 200))) blue++;
	}
	return { green, blue };
}

/** Decodes an 8-bit RGB/RGBA PNG into RGBA. */
export function decodePng(png) {
	const buf = Buffer.from(png);
	let offset = 8;
	let width = 0;
	let height = 0;
	let channels = 4;
	const idat = [];
	while (offset < buf.length) {
		const length = buf.readUInt32BE(offset);
		const type = buf.toString('ascii', offset + 4, offset + 8);
		const data = buf.subarray(offset + 8, offset + 8 + length);
		if (type === 'IHDR') {
			width = data.readUInt32BE(0);
			height = data.readUInt32BE(4);
			channels = data[9] === 6 ? 4 : 3;
		} else if (type === 'IDAT') {
			idat.push(data);
		}
		offset += 12 + length;
	}
	const raw = inflateSync(Buffer.concat(idat));
	const stride = width * channels;
	const rows = new Uint8Array(stride * height);
	for (let y = 0; y < height; y++) {
		const filter = raw[y * (stride + 1)];
		const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
		for (let x = 0; x < stride; x++) {
			const left = x >= channels ? rows[y * stride + x - channels] : 0;
			const up = y > 0 ? rows[(y - 1) * stride + x] : 0;
			const upLeft = y > 0 && x >= channels ? rows[(y - 1) * stride + x - channels] : 0;
			let v = line[x];
			if (filter === 1) v += left;
			else if (filter === 2) v += up;
			else if (filter === 3) v += (left + up) >> 1;
			else if (filter === 4) {
				const p = left + up - upLeft;
				const pa = Math.abs(p - left);
				const pb = Math.abs(p - up);
				const pc = Math.abs(p - upLeft);
				v += pa <= pb && pa <= pc ? left : pb <= pc ? up : upLeft;
			}
			rows[y * stride + x] = v & 255;
		}
	}
	const rgba = new Uint8Array(width * height * 4);
	for (let i = 0, j = 0; i < rows.length; i += channels, j += 4) {
		rgba[j] = rows[i];
		rgba[j + 1] = rows[i + 1];
		rgba[j + 2] = rows[i + 2];
		rgba[j + 3] = channels === 4 ? rows[i + 3] : 255;
	}
	return { width, height, data: rgba };
}
