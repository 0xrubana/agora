import type { Schemas } from '@agora/api-client';
import { unwrap } from '#lib/server/api.ts';
import { docStatus } from '#lib/labels.ts';

export const load = async ({ locals, url }) => {
	const wanted = url.searchParams.get('status') ?? '';
	const status = wanted in docStatus ? (wanted as Schemas['Status']) : undefined;
	const region = url.searchParams.get('wilayah') ?? '';
	const [rows, blocks] = await Promise.all([
		locals.api.GET('/v1/me/responses', { params: { query: { status, region, page: Number(url.searchParams.get('hal')) || 1 } } }),
		locals.api.GET('/v1/me/blocks')
	]);
	return { wanted, region, rows: unwrap(rows), blocks: unwrap(blocks) };
};
