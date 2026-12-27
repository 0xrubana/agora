import type { Schemas } from '@agora/api-client';
import { fail, redirect, type Cookies } from '@sveltejs/kit';

export const COOKIE = 'agora_responden';
const FRESH = 'agora_kode_baru';
const options = { path: '/', httpOnly: true, sameSite: 'lax' } as const;

type Result = { data?: Schemas['Entered']; error?: unknown; response: Response };
export type Step = { step?: 'kode_pribadi'; error?: string };

export function messageOf(result: { error?: unknown }): string {
	const body = result.error;
	if (body && typeof body === 'object' && 'message' in body && typeof body.message === 'string') return body.message;
	return 'Halaman ini sedang tidak bisa diproses. Coba lagi sebentar.';
}

/** Melanjutkan menurut jawaban API: mulai mengisi, atau meminta kode pribadi. */
export function proceed(cookies: Cookies, secure: boolean, result: Result) {
	const data = result.data;
	if (!data) return fail<Step>(result.response.status, { error: messageOf(result) });
	if (data.langkah === 'kode_pribadi') return { step: 'kode_pribadi' } satisfies Step;
	if (data.langkah === 'data_diri') return fail<Step>(409, { error: 'Buka tautan ini dari awal.' });
	cookies.set(COOKIE, data.token, { ...options, secure, expires: new Date(data.expires_at) });
	if (data.kode_pribadi) {
		// Ditampilkan sekali di halaman berikutnya, lalu dihapus.
		cookies.set(FRESH, data.kode_pribadi, { ...options, secure, maxAge: 600 });
		redirect(303, '/kode-pribadi');
	}
	redirect(303, '/isi');
}

export const freshCode = (cookies: Cookies) => cookies.get(FRESH);
export const forgetCode = (cookies: Cookies) => cookies.delete(FRESH, options);
export const signOut = (cookies: Cookies) => cookies.delete(COOKIE, options);
export const text = (form: FormData, name: string) => String(form.get(name) ?? '').trim();
