import { redirect } from '@sveltejs/kit';
import { clearSession } from '#lib/server/session.ts';

export const POST = async ({ locals, cookies }) => {
	await locals.api.POST('/v1/auth/logout');
	clearSession(cookies);
	redirect(303, '/masuk');
};
