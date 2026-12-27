import { fail, redirect } from '@sveltejs/kit';
import { messageOf, unwrap } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';

// Hanya untuk memastikan yang membuka halaman ini berhak menyusun kuesioner.
export const load = async ({ locals }) => {
	unwrap(await locals.api.GET('/v1/forms'));
};

export const actions = {
	default: async ({ request, locals }) => {
		const form = await request.formData();
		const values = {
			title: text(form, 'title'),
			code: text(form, 'code'),
			template: text(form, 'template') === 'pendataan_keluarga' ? ('pendataan_keluarga' as const) : ('kerangka' as const)
		};
		const result = await locals.api.POST('/v1/forms', { body: values });
		if (!result.data) return fail(result.response.status, { values, error: messageOf(result) });
		redirect(303, `/kuesioner/${result.data.form.id}`);
	}
};
