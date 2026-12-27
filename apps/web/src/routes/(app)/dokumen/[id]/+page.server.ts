import type { Schemas } from '@agora/api-client';
import { redirect } from '@sveltejs/kit';
import { messageOf, refuse, reply, unwrap } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';

export const load = async ({ locals, params }) => ({
	detail: unwrap(await locals.api.GET('/v1/responses/{id}', { params: { path: { id: params.id } } }))
});

export const actions = {
	visit: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/responses/{id}/visits', {
			params: { path: { id: params.id } },
			body: { outcome: text(form, 'outcome') as Schemas['Outcome'], note: text(form, 'note'), close: form.has('close') }
		});
		return reply(result, 'Kunjungan dicatat.');
	},
	review: async ({ request, locals, params }) => {
		const form = await request.formData();
		const decision = text(form, 'decision') as Schemas['Decision'];
		const result = await locals.api.POST('/v1/responses/{id}/review', {
			params: { path: { id: params.id } },
			body: { decision, note: text(form, 'note'), notes: JSON.parse(text(form, 'notes') || '[]') }
		});
		if (!result.response.ok) return refuse(messageOf(result), result.response.status);
		const back = text(form, 'back');
		// Go on to the list, so the next document can be opened right away.
		if (back.startsWith('/kegiatan/')) redirect(303, back);
		return { ok: decision === 'disetujui' ? 'Dokumen disetujui.' : 'Dokumen dikembalikan.' };
	},
	reopen: async ({ request, locals, params }) => {
		const reason = text(await request.formData(), 'reason');
		return reply(await locals.api.POST('/v1/responses/{id}/reopen', { params: { path: { id: params.id } }, body: { reason } }), 'Dokumen ditugaskan lagi.');
	},
	replace: async ({ request, locals, params }) => {
		const reason = text(await request.formData(), 'reason');
		return reply(
			await locals.api.POST('/v1/responses/{id}/replacement', { params: { path: { id: params.id } }, body: { reason } }),
			'Penggantian sampel diajukan. Metodolog akan memutuskannya.'
		);
	}
};
