import { fail, redirect } from '@sveltejs/kit';
import { messageOf } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';

export const load = ({ locals }) => ({ required: locals.user?.must_change_password ?? false });

export const actions = {
	default: async ({ request, locals }) => {
		const form = await request.formData();
		const next = text(form, 'new');
		if (next !== text(form, 'repeat')) return fail(422, { error: 'The two new passwords do not match.' });
		const result = await locals.api.POST('/v1/auth/password', {
			body: { current: text(form, 'current'), new: next }
		});
		if (!result.response.ok) return fail(result.response.status, { error: messageOf(result) });
		redirect(303, '/?sandi=diganti');
	}
};
