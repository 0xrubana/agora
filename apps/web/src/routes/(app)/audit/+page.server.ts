import { reply, unwrap } from '#lib/server/api.ts';

export const load = async ({ locals, url }) => {
	const before = Number(url.searchParams.get('sebelum')) || undefined;
	const [entries, queue, org] = await Promise.all([
		locals.api.GET('/v1/audit', { params: { query: { before } } }),
		locals.api.GET('/v1/notifications'),
		locals.api.GET('/v1/organization')
	]);
	return { before, entries: unwrap(entries), queue: unwrap(queue), org: unwrap(org) };
};

export const actions = {
	settings: async ({ request, locals }) => {
		const require_two_factor = (await request.formData()).has('require_two_factor');
		return reply(await locals.api.PUT('/v1/organization', { body: { require_two_factor } }), 'Pengaturan disimpan.');
	}
};
