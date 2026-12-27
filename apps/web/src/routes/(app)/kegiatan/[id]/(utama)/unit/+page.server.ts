import { reply, unwrap } from '#lib/server/api.ts';
import { file } from '#lib/server/form.ts';

export const load = async ({ locals, params, url }) => {
	const query = {
		q: url.searchParams.get('q') ?? '',
		region: url.searchParams.get('wilayah') ?? '',
		page: Number(url.searchParams.get('hal')) || 1
	};
	const units = await locals.api.GET('/v1/campaigns/{id}/units', { params: { path: { id: params.id }, query } });
	return { ...query, units: unwrap(units) };
};

export const actions = {
	import: async ({ request, locals, params }) => {
		const csv = await file(await request.formData());
		const result = await locals.api.POST('/v1/campaigns/{id}/units', { params: { path: { id: params.id } }, body: { csv } });
		return reply(result, `${result.data?.added} unit ditambahkan.`);
	}
};
