import { error, redirect } from '@sveltejs/kit';
import { messageOf, signOut } from '#lib/server/session.ts';

export const load = async ({ locals, cookies }) => {
	if (!locals.signedIn) redirect(303, '/');
	const result = await locals.api.GET('/cawi/v1/document');
	if (result.response.status === 401) {
		signOut(cookies);
		redirect(303, '/');
	}
	if (!result.data) error(result.response.status, messageOf(result));
	return { document: result.data };
};
