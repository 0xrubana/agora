import type { Cookies } from '@sveltejs/kit';
import type { Schemas } from '@agora/api-client';

const COOKIE = 'agora_sesi';

export const readToken = (cookies: Cookies) => cookies.get(COOKIE);

export function saveSession(cookies: Cookies, url: URL, session: Schemas['Session']) {
	cookies.set(COOKIE, session.token, {
		path: '/',
		httpOnly: true,
		sameSite: 'lax',
		secure: url.protocol === 'https:',
		expires: new Date(session.expires_at)
	});
}

export const clearSession = (cookies: Cookies) => cookies.delete(COOKIE, { path: '/' });
