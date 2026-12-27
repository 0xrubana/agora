import { reply, unwrap } from '#lib/server/api.ts';
import { integer, text } from '#lib/server/form.ts';
import type { Schemas } from '@agora/api-client';

export const load = async ({ locals }) => {
	const manager = locals.user?.roles.includes('manajer_kegiatan');
	return { forms: manager ? unwrap(await locals.api.GET('/v1/published-forms')) : [] };
};

const KINDS: Schemas['StageKind'][] = ['listing', 'sampling', 'pendataan'];

export const actions = {
	status: async ({ request, locals, params }) => {
		const wanted = text(await request.formData(), 'status');
		const status = wanted === 'ditutup' ? 'ditutup' : 'berjalan';
		const result = await locals.api.PUT('/v1/campaigns/{id}/status', { params: { path: { id: params.id } }, body: { status } });
		return reply(result, status === 'berjalan' ? 'Kegiatan berjalan.' : 'Kegiatan ditutup.');
	},
	stage: async ({ request, locals, params }) => {
		const form = await request.formData();
		const [form_id, version] = text(form, 'form').split('/');
		const body: Schemas['StageInput'] = {
			kind: KINDS.find((k) => k === text(form, 'kind')) ?? 'pendataan',
			name: text(form, 'name'),
			starts_on: text(form, 'starts_on'),
			ends_on: text(form, 'ends_on'),
			completion_pct: integer(form, 'completion_pct'),
			form_id: form_id || null,
			form_version: form_id ? Number(version) : null
		};
		const id = text(form, 'id');
		if (id) return reply(await locals.api.PUT('/v1/stages/{id}', { params: { path: { id } }, body }), 'Tahap disimpan.');
		return reply(await locals.api.POST('/v1/campaigns/{id}/stages', { params: { path: { id: params.id } }, body }), 'Tahap ditambahkan.');
	},
	remove: async ({ request, locals }) => {
		const id = text(await request.formData(), 'id');
		return reply(await locals.api.DELETE('/v1/stages/{id}', { params: { path: { id } } }), 'Tahap dihapus.');
	}
};
