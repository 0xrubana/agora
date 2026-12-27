import { unwrap } from '#lib/server/api.ts';

export const load = async ({ locals, url }) => {
	const q = url.searchParams.get('q') ?? '';
	const page = Math.min(Math.max(Math.trunc(Number(url.searchParams.get('hal'))) || 1, 1), 1_000_000);
	const result = unwrap(await locals.api.GET('/v1/users', { params: { query: { q, page } } }));
	return { q, page, pages: Math.max(Math.ceil(result.total / result.page_size), 1), ...result };
};
