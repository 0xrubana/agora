import { error, redirect } from '@sveltejs/kit';
import type { Handle } from '@sveltejs/kit/hooks';
import { createApiClient } from '@agora/api-client';
import { AGORA_API_URL } from '$app/env/private';
import { effectiveRoles } from '#lib/roles.ts';
import { clearSession, readToken } from '#lib/server/session.ts';

const NEXT_STEP = { kode: '/kode', ganti_sandi: '/ganti-sandi', aktifkan_dua_faktor: '/dua-faktor' } as const;

// Role permissions are checked by the API. Only the signed-in state is checked here.
export const handle: Handle = async ({ event, resolve }) => {
	const token = readToken(event.cookies);
	event.locals.api = createApiClient(AGORA_API_URL, token);
	event.locals.user = null;
	event.locals.raw = (path, init) =>
		fetch(AGORA_API_URL + path, { ...init, headers: { ...init?.headers, Authorization: `Bearer ${token}` } });

	if (token) {
		const me = await event.locals.api.GET('/v1/auth/me').catch(() => null);
		if (me?.data) event.locals.user = { ...me.data, roles: effectiveRoles(me.data.roles) };
		else if (me?.response.status === 401) clearSession(event.cookies);
		else error(503, 'The AGORA server cannot be reached. Try again shortly.');
	}

	const route = event.route.id;
	const user = event.locals.user;
	if (route && route !== '/masuk') {
		if (!user) redirect(303, '/masuk');
		const step = user.needs && NEXT_STEP[user.needs];
		if (step && route !== step && route !== '/keluar') redirect(303, step);
	}

	const response = await resolve(event);
	response.headers.set('Cache-Control', 'no-store');
	response.headers.set('X-Content-Type-Options', 'nosniff');
	response.headers.set('X-Frame-Options', 'DENY');
	response.headers.set('Referrer-Policy', 'same-origin');
	return response;
};
