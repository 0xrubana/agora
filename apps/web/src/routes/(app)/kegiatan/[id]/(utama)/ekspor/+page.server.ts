import { messageOf, refuse, reply, unwrap } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';
import type { Schemas } from '@agora/api-client';

export const load = async ({ locals, params }) => ({
	jobs: unwrap(await locals.api.GET('/v1/campaigns/{id}/exports', { params: { path: { id: params.id } } }))
});

type Request = Schemas['ExportRequest'];
const FORMATS: Request['format'][] = ['csv', 'parquet', 'stata', 'spss'];
const LEVELS: Request['level'][] = ['umum', 'terbatas', 'rahasia'];

export const actions = {
	request: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/campaigns/{id}/exports', {
			params: { path: { id: params.id } },
			body: {
				stage_id: text(form, 'stage_id'),
				format: FORMATS.find((f) => f === text(form, 'format')) ?? 'csv',
				level: LEVELS.find((l) => l === text(form, 'level')) ?? 'umum',
				quasi: text(form, 'quasi').split(/[\s,;]+/).filter(Boolean),
				purpose: text(form, 'purpose')
			}
		});
		return reply(result, 'Permintaan ekspor dicatat. Halaman ini memperbarui diri saat berkasnya siap.');
	},
	decide: async ({ request, locals, params }) => {
		const form = await request.formData();
		const approve = text(form, 'approve') === 'ya';
		const result = await locals.api.POST('/v1/campaigns/{id}/exports/{job}/decision', {
			params: { path: { id: params.id, job: text(form, 'id') } },
			body: { approve }
		});
		return result.response.ok ? { ok: approve ? 'Ekspor diizinkan.' : 'Ekspor ditolak.' } : refuse(messageOf(result), result.response.status);
	}
};
