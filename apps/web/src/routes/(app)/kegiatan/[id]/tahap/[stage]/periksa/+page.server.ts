import { reply, unwrap } from '#lib/server/api.ts';
import { docStatus } from '#lib/labels.ts';
import type { Schemas } from '@agora/api-client';

export const load = async ({ locals, params, url }) => {
	const wanted = url.searchParams.get('status') ?? 'terkirim';
	const status = wanted in docStatus ? (wanted as Schemas['Status']) : undefined;
	const query = {
		status,
		flagged: wanted === 'tanda',
		region: url.searchParams.get('wilayah') ?? '',
		page: Number(url.searchParams.get('hal')) || 1
	};
	const rows = await locals.api.GET('/v1/stages/{id}/responses', { params: { path: { id: params.stage }, query } });
	return { wanted, region: query.region, rows: unwrap(rows) };
};

export const actions = {
	finalize: async ({ locals, params }) => {
		const result = await locals.api.POST('/v1/stages/{id}/finalize', { params: { path: { id: params.stage } } });
		return reply(result, `${result.data?.count} dokumen menjadi final.`);
	}
};
