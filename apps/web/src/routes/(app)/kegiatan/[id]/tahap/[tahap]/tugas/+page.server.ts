import { reply, unwrap } from '#lib/server/api.ts';
import { crew } from '#lib/server/campaign.ts';
import { file, optional, text } from '#lib/server/form.ts';

export const load = async ({ locals, params, url }) => {
	const region = url.searchParams.get('wilayah') ?? '';
	const [status, workers] = await Promise.all([
		locals.api.GET('/v1/stages/{id}/assignments', { params: { path: { id: params.tahap }, query: { region } } }),
		crew(locals, params.id)
	]);
	return { region, status: unwrap(status), crew: workers };
};

export const actions = {
	assign: async ({ request, locals, params }) => {
		const form = await request.formData();
		const mode = text(form, 'mode');
		const deadline = optional(form, 'deadline');
		const body =
			mode === 'csv'
				? { mode: 'csv' as const, csv: await file(form), deadline }
				: mode === 'wilayah'
					? { mode: 'wilayah' as const, region: text(form, 'region').trim(), to: text(form, 'to'), deadline }
					: { mode: 'otomatis' as const, deadline };
		const result = await locals.api.POST('/v1/stages/{id}/assignments', { params: { path: { id: params.tahap } }, body });
		return reply(result, `${result.data?.assigned} unit dibagikan.`);
	},
	transfer: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/stages/{id}/assignments/transfer', {
			params: { path: { id: params.tahap } },
			body: { from: text(form, 'from'), to: text(form, 'to'), reason: text(form, 'reason') }
		});
		return reply(result, `${result.data?.assigned} tugas dialihkan.`);
	}
};
