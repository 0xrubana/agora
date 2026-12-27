import { AGORA_CAWI_URL } from '$app/env/private';
import { reply, unwrap } from '#lib/server/api.ts';
import { endOfDay, integer, optional, text } from '#lib/server/form.ts';
import type { Schemas } from '@agora/api-client';

export const load = async ({ locals, params, url }) => {
	const path = { id: params.stage };
	const page = Number(url.searchParams.get('hal')) || 1;
	const [unique, generic, candidates, mail] = await Promise.all([
		locals.api.GET('/v1/stages/{id}/links', { params: { path, query: { kind: 'unik', page } } }),
		locals.api.GET('/v1/stages/{id}/links', { params: { path, query: { kind: 'generik', page: 1 } } }),
		locals.api.GET('/v1/stages/{id}/candidates', { params: { path } }),
		locals.api.GET('/v1/notifications')
	]);
	return { page, base: AGORA_CAWI_URL, unique: unwrap(unique), generic: unwrap(generic), candidates: unwrap(candidates), mailReady: mail.data?.configured ?? true };
};

const VERIFICATIONS: Schemas['Verification'][] = ['tanpa', 'email', 'kode_wilayah'];

export const actions = {
	invite: async ({ request, locals, params }) => {
		const expires_at = endOfDay(text(await request.formData(), 'until'));
		const result = await locals.api.POST('/v1/stages/{id}/invitations', { params: { path: { id: params.stage } }, body: { expires_at } });
		return reply(result, result.data?.created ? `${result.data.created} undangan dibuat.` : 'Tidak ada undangan baru. Unit lainnya sudah punya undangan atau sudah dibagikan ke petugas.');
	},
	email: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/stages/{id}/invitations/email', {
			params: { path: { id: params.stage } },
			body: { base_url: AGORA_CAWI_URL, subject: text(form, 'subject'), body: text(form, 'body') }
		});
		const without = result.data?.without_email;
		return reply(result, `${result.data?.queued} email siap dikirim.${without ? ` ${without} unit tidak punya alamat email.` : ''}`);
	},
	generic: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/stages/{id}/links', {
			params: { path: { id: params.stage } },
			body: {
				label: text(form, 'label'),
				region_code: text(form, 'region_code').trim(),
				quota: integer(form, 'quota') || null,
				verification: VERIFICATIONS.find((v) => v === optional(form, 'verification')) ?? 'tanpa',
				expires_at: endOfDay(text(form, 'until'))
			}
		});
		return reply(result, 'Tautan umum dibuat.');
	},
	revoke: async ({ request, locals, params }) => {
		const link = text(await request.formData(), 'id');
		return reply(await locals.api.DELETE('/v1/stages/{id}/links/{link}', { params: { path: { id: params.stage, link } } }), 'Tautan dicabut dan langsung tidak berlaku.');
	},
	reissue: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/stages/{id}/links/{link}/reissue', {
			params: { path: { id: params.stage, link: text(form, 'id') } },
			body: { expires_at: endOfDay(text(form, 'until')) }
		});
		return reply(result, 'Tautan baru dibuat. Tautan lama tidak berlaku lagi.');
	},
	match: async ({ request, locals }) => {
		const form = await request.formData();
		const unit_code = optional(form, 'unit_code');
		const result = await locals.api.POST('/v1/responses/{id}/match', { params: { path: { id: text(form, 'id') } }, body: { unit_code } });
		return reply(result, unit_code ? `Isian dicocokkan dengan ${unit_code}.` : 'Isian disimpan terpisah dari estimasi.');
	}
};
