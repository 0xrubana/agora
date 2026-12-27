import { redirect } from '@sveltejs/kit';
import { forgetCode, freshCode } from '#lib/server/session.ts';

export const load = ({ cookies }) => {
	const code = freshCode(cookies);
	if (!code) redirect(303, '/isi');
	return { code };
};

export const actions = {
	default: ({ cookies }) => {
		forgetCode(cookies);
		redirect(303, '/isi');
	}
};
