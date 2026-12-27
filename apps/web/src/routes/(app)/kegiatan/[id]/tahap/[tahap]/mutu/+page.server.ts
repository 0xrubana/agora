import { reply, unwrap } from '#lib/server/api.ts';
import { crew } from '#lib/server/campaign.ts';
import { integer, text } from '#lib/server/form.ts';

export const load = async ({ locals, params }) => {
	const path = { params: { path: { id: params.tahap } } };
	const [repeats, patterns, workers] = await Promise.all([
		locals.api.GET('/v1/stages/{id}/reinterviews', path),
		locals.api.GET('/v1/stages/{id}/patterns', path),
		crew(locals, params.id)
	]);
	return { repeats: unwrap(repeats), patterns: unwrap(patterns), crew: workers };
};

export const actions = {
	choose: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/stages/{id}/reinterviews', {
			params: { path: { id: params.tahap } },
			body: { per_worker: integer(form, 'per_worker'), to: text(form, 'to') }
		});
		return reply(result, `${result.data?.count} dokumen dipilih acak dan masuk daftar tugas pewawancara ulang.`);
	}
};
