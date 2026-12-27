import { redirect } from '@sveltejs/kit';
import { reply } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';

export const load = ({ locals }) => {
	if (locals.user?.needs !== 'kode') redirect(303, '/');
};

export const actions = {
	default: async ({ request, locals }) => {
		const code = text(await request.formData(), 'code');
		const result = await locals.api.POST('/v1/auth/two-factor/verify', { body: { code } });
		if (result.response.ok) redirect(303, '/');
		return reply(result, '');
	}
};
