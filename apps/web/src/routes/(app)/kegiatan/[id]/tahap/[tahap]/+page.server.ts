import { reply, unwrap } from '#lib/server/api.ts';
import { crew } from '#lib/server/campaign.ts';
import { file, optional, text } from '#lib/server/form.ts';

export const load = async ({ locals, params, parent, url }) => {
	const { stage } = await parent();
	const path = { id: params.tahap };
	if (stage.kind === 'listing') {
		const reviewer = locals.user?.roles.some((r) => r === 'manajer_kegiatan' || r === 'pengawas');
		if (!reviewer) return { blocks: [], crew: [] };
		const [blocks, workers] = await Promise.all([locals.api.GET('/v1/stages/{id}/blocks', { params: { path } }), crew(locals, params.id)]);
		return { blocks: unwrap(blocks), crew: workers };
	}
	const region = url.searchParams.get('wilayah') ?? '';
	const [board, regions, targets] = await Promise.all([
		locals.api.GET('/v1/stages/{id}/dashboard', { params: { path, query: { region } } }),
		locals.api.GET('/v1/regions', { params: { query: { parent: region } } }),
		locals.api.GET('/v1/stages/{id}/targets', { params: { path } })
	]);
	return { region, board: unwrap(board), path: regions.data?.path ?? [], targets: unwrap(targets).length };
};

export const actions = {
	targets: async ({ request, locals, params }) => {
		const csv = await file(await request.formData());
		const result = await locals.api.PUT('/v1/stages/{id}/targets', { params: { path: { id: params.tahap } }, body: { csv } });
		return reply(result, `Target ${result.data?.length} wilayah disimpan.`);
	},
	blocks: async ({ request, locals, params }) => {
		const form = await request.formData();
		const regions = form.getAll('region').map(String);
		if (!regions.length) return { error: 'Pilih paling sedikit satu blok.' };
		const result = await locals.api.POST('/v1/stages/{id}/blocks', {
			params: { path: { id: params.tahap } },
			body: { regions, to: text(form, 'to'), deadline: optional(form, 'deadline') }
		});
		return reply(result, `${regions.length} blok ditugaskan.`);
	}
};
