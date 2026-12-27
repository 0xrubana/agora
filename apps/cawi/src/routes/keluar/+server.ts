import { redirect } from '@sveltejs/kit';
import { signOut } from '#lib/server/session.ts';

export const POST = ({ cookies }) => {
	signOut(cookies);
	redirect(303, '/');
};
