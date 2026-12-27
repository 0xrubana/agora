import { fail } from '@sveltejs/kit';
import { messageOf, unwrap } from '#lib/server/api.ts';
import { readUser } from '#lib/server/form.ts';

// Hanya untuk memastikan yang membuka halaman ini berhak mengelola pengguna.
export const load = async ({ locals }) => {
	unwrap(await locals.api.GET('/v1/users'));
};

export const actions = {
	default: async ({ request, locals }) => {
		const { active: _, ...body } = readUser(await request.formData());
		const result = await locals.api.POST('/v1/users', { body });
		if (!result.data) {
			return fail(result.response.status, { values: { ...body, active: true }, error: messageOf(result) });
		}
		return { created: result.data };
	}
};
