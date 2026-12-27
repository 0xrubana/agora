import { fail, redirect } from '@sveltejs/kit';
import { messageOf } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';
import { saveSession } from '#lib/server/session.ts';

export const load = ({ locals }) => {
	if (locals.user) redirect(303, '/');
};

export const actions = {
	default: async ({ request, cookies, url, locals }) => {
		const form = await request.formData();
		const email = text(form, 'email');
		const result = await locals.api
			.POST('/v1/auth/login', { body: { email, password: text(form, 'password') } })
			.catch(() => null);
		if (!result) return fail(503, { email, error: 'The AGORA server cannot be reached. Try again shortly.' });
		if (!result.data) return fail(result.response.status, { email, error: messageOf(result) });
		saveSession(cookies, url, result.data);
		redirect(303, '/');
	}
};
