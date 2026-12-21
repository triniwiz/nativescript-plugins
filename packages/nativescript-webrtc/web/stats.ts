import { settle } from './errors';

/** A read-only map of stats objects keyed by `id`, as in browsers. */
export class RTCStatsReport extends Map<string, Record<string, any>> {}

/** Resolves the native layer's stats entries as an `RTCStatsReport`; layers without stats give an empty one. */
export function statsReport(source: any): Promise<RTCStatsReport> {
	if (typeof source?.getStats !== 'function') return Promise.resolve(new RTCStatsReport());
	return settle(() => source.getStats()).then((entries: Record<string, any>[]) => {
		const report = new RTCStatsReport();
		if (entries) {
			for (const entry of entries) {
				if (entry && entry.id != null) report.set(entry.id, entry);
			}
		}
		return report;
	});
}
