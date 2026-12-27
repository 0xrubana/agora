import { error, fail } from '@sveltejs/kit';
import { messageOf, proceed, text, type Step } from '#lib/server/session.ts';

/**
 * Halaman dibuka tanpa langsung memulai sesi, karena pratinjau tautan di aplikasi pesan dan
 * pemindai email ikut membuka alamat ini.
 */
export const load = () => ({});

export const actions = {
	open: async ({ request, locals, params, cookies, url }) => {
		const resume_code = text(await request.formData(), 'resume_code');
		const result = await locals.api.POST('/cawi/v1/enter', { body: { token: params.token, resume_code } });
		if (result.data?.langkah === 'data_diri') return { person: result.data };
		return proceed(cookies, url.protocol === 'https:', result);
	},
	email: async ({ request, locals, params }) => {
		const form = await request.formData();
		const values = read(form);
		const person = JSON.parse(text(form, 'person'));
		const result = await locals.api.POST('/cawi/v1/email-code', { body: { token: params.token, email: values.email } });
		if (!result.response.ok) return fail(result.response.status, { person, values, error: messageOf(result) });
		return { person, values, sent: true };
	},
	start: async ({ request, locals, params, cookies, url }) => {
		const form = await request.formData();
		// Kolom tersembunyi; hanya terisi oleh program pengirim otomatis.
		if (text(form, 'website')) error(400, 'Permintaan tidak bisa diproses.');
		const values = read(form);
		const person = JSON.parse(text(form, 'person'));
		const result = await locals.api.POST('/cawi/v1/start', { body: { token: params.token, ...values, email_code: text(form, 'email_code') } });
		if (!result.data) return fail(result.response.status, { person, values, sent: !!text(form, 'sent'), error: messageOf(result) } as Step & object);
		return proceed(cookies, url.protocol === 'https:', result);
	}
};

const read = (form: FormData) => ({
	name: text(form, 'name'),
	address: text(form, 'address'),
	email: text(form, 'email'),
	region_code: text(form, 'region_code')
});
