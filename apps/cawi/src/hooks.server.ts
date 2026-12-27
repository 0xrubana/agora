import type { Handle } from '@sveltejs/kit/hooks';
import { createApiClient } from '@agora/api-client';
import { AGORA_API_URL } from '$app/env/private';
import { COOKIE } from '#lib/server/session.ts';

export const handle: Handle = async ({ event, resolve }) => {
	const token = event.cookies.get(COOKIE);
	// Alamat pengunjung dipakai API untuk membatasi percobaan kode.
	const headers: Record<string, string> = { 'x-agora-pengunjung': event.getClientAddress() };
	if (token) headers.Authorization = `Bearer ${token}`;
	event.locals.signedIn = !!token;
	event.locals.api = createApiClient(AGORA_API_URL, token, headers);
	event.locals.raw = (path, init) => fetch(AGORA_API_URL + path, { ...init, headers: { ...init?.headers, ...headers } });

	const response = await resolve(event);
	response.headers.set('Cache-Control', 'no-store');
	response.headers.set('X-Content-Type-Options', 'nosniff');
	response.headers.set('X-Frame-Options', 'DENY');
	// Alamat halaman bisa memuat tautan pribadi, jadi tidak diteruskan ke situs lain. Bukan
	// `no-referrer`, karena itu mengosongkan Origin dan formulir kita sendiri ikut ditolak.
	response.headers.set('Referrer-Policy', 'same-origin');
	response.headers.set('X-Robots-Tag', 'noindex');
	return response;
};
