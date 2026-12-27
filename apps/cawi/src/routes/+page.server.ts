import { proceed, text } from '#lib/server/session.ts';

export const load = ({ locals }) => ({ signedIn: locals.signedIn });

export const actions = {
	enter: async ({ request, locals, cookies, url }) => {
		const form = await request.formData();
		const code = text(form, 'code');
		const result = await locals.api.POST('/cawi/v1/enter', { body: { code, resume_code: text(form, 'resume_code') } });
		const next = proceed(cookies, url.protocol === 'https:', result);
		return 'step' in next ? { ...next, code } : next;
	},
	resume: async ({ request, locals, cookies, url }) =>
		proceed(cookies, url.protocol === 'https:', await locals.api.POST('/cawi/v1/resume', { body: { code: text(await request.formData(), 'resume') } }))
};
