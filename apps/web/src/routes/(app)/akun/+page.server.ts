import { reply } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';

export const actions = {
	disable: async ({ request, locals }) => {
		const code = text(await request.formData(), 'code');
		return reply(await locals.api.POST('/v1/auth/two-factor/disable', { body: { code } }), 'Autentikasi dua faktor dimatikan.');
	}
};
