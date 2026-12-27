import type { Schemas } from '@agora/api-client';
import { fail } from '@sveltejs/kit';
import { messageOf, reply, unwrap } from '#lib/server/api.ts';
import { optional, readUser, text } from '#lib/server/form.ts';

export const load = async ({ locals, params }) => {
	const path = { params: { path: { id: params.id } } };
	const [user, scopes, campaigns] = await Promise.all([
		locals.api.GET('/v1/users/{id}', path),
		locals.api.GET('/v1/users/{id}/scopes', path),
		locals.api.GET('/v1/campaigns')
	]);
	return { user: unwrap(user), scopes: unwrap(scopes), campaigns: unwrap(campaigns) };
};

export const actions = {
	save: async ({ request, locals, params }) => {
		const values = readUser(await request.formData());
		const result = await locals.api.PUT('/v1/users/{id}', { params: { path: { id: params.id } }, body: values });
		if (!result.data) return fail(result.response.status, { values, error: messageOf(result) });
		return { saved: true };
	},
	scopes: async ({ request, locals, params }) => {
		const form = await request.formData();
		const body: Schemas['Scope'][] = JSON.parse(text(form, 'scopes'));
		const role = optional(form, 'role');
		if (role) body.push({ role: role as Schemas['Role'], campaign_id: optional(form, 'campaign'), region_code: text(form, 'region').trim() });
		return reply(await locals.api.PUT('/v1/users/{id}/scopes', { params: { path: { id: params.id } }, body }), 'Cakupan peran disimpan.');
	},
	reset: async ({ locals, params }) => {
		const result = await locals.api.POST('/v1/users/{id}/password', { params: { path: { id: params.id } } });
		if (!result.data) return fail(result.response.status, { error: messageOf(result) });
		return { reset: result.data };
	}
};
