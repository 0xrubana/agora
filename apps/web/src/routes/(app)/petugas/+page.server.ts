import { messageOf, refuse, reply, unwrap } from '#lib/server/api.ts';
import { file, optional, text } from '#lib/server/form.ts';

export const load = async ({ locals, url }) => {
	const q = url.searchParams.get('q') ?? '';
	const [workers, campaigns] = await Promise.all([
		locals.api.GET('/v1/workers', { params: { query: { q } } }),
		locals.api.GET('/v1/campaigns')
	]);
	return { q, workers: unwrap(workers), campaigns: unwrap(campaigns).filter((c) => c.status !== 'ditutup') };
};

export const actions = {
	save: async ({ request, locals }) => {
		const form = await request.formData();
		const id = text(form, 'id');
		const body = {
			code: text(form, 'code'),
			name: text(form, 'name'),
			phone: text(form, 'phone'),
			email: text(form, 'email'),
			region_code: text(form, 'region_code').trim(),
			notes: text(form, 'notes'),
			active: !id || form.has('active')
		};
		const result = id
			? await locals.api.PUT('/v1/workers/{id}', { params: { path: { id } }, body })
			: await locals.api.POST('/v1/workers', { body });
		return reply(result, id ? 'Perubahan disimpan.' : 'Petugas ditambahkan.');
	},
	import: async ({ request, locals }) => {
		const csv = await file(await request.formData());
		const result = await locals.api.POST('/v1/workers/import', { body: { csv } });
		return reply(result, `${result.data?.added} petugas diunggah.`);
	},
	account: async ({ request, locals }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/workers/{id}/account', {
			params: { path: { id: text(form, 'id') } },
			body: {
				role: text(form, 'role') === 'pengawas' ? 'pengawas' : 'petugas',
				campaign_id: optional(form, 'campaign_id'),
				region_code: text(form, 'region_code').trim()
			}
		});
		if (!result.data) return refuse(messageOf(result), result.response.status);
		return { account: result.data };
	}
};
