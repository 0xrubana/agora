import { redirect } from '@sveltejs/kit';
import { refuse, messageOf, unwrap } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';

export const load = async ({ locals }) => {
	const required = locals.user?.needs === 'aktifkan_dua_faktor';
	if (locals.user?.two_factor) return { required, setup: null };
	return { required, setup: unwrap(await locals.api.POST('/v1/auth/two-factor/setup')) };
};

export const actions = {
	default: async ({ request, locals }) => {
		const code = text(await request.formData(), 'code');
		const result = await locals.api.POST('/v1/auth/two-factor/enable', { body: { code } });
		if (result.response.status === 401) redirect(303, '/masuk');
		return result.data ? { codes: result.data.codes } : refuse(messageOf(result), result.response.status);
	}
};
