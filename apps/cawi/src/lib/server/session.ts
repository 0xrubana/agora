import type { Schemas } from '@agora/api-client';
import { fail, redirect, type Cookies } from '@sveltejs/kit';

export const COOKIE = 'agora_respondent';
const FRESH = 'agora_new_code';
const options = { path: '/', httpOnly: true, sameSite: 'lax' } as const;

type Result = { data?: Schemas['Entered']; error?: unknown; response: Response };
export type Step = { step?: 'kode_pribadi'; error?: string };

export function messageOf(result: { error?: unknown }): string {
	const body = result.error;
	if (body && typeof body === 'object' && 'message' in body && typeof body.message === 'string') return body.message;
	return 'This page cannot be processed right now. Try again shortly.';
}

/** Continues according to the API's reply: start filling in, or ask for the personal code. */
export function proceed(cookies: Cookies, secure: boolean, result: Result) {
	const data = result.data;
	if (!data) return fail<Step>(result.response.status, { error: messageOf(result) });
	if (data.step === 'kode_pribadi') return { step: 'kode_pribadi' } satisfies Step;
	if (data.step === 'data_diri') return fail<Step>(409, { error: 'Open this link from the start.' });
	cookies.set(COOKIE, data.token, { ...options, secure, expires: new Date(data.expires_at) });
	if (data.personal_code) {
		// Shown once on the next page, then removed.
		cookies.set(FRESH, data.personal_code, { ...options, secure, maxAge: 600 });
		redirect(303, '/kode-pribadi');
	}
	redirect(303, '/isi');
}

export const freshCode = (cookies: Cookies) => cookies.get(FRESH);
export const forgetCode = (cookies: Cookies) => cookies.delete(FRESH, options);
export const signOut = (cookies: Cookies) => cookies.delete(COOKIE, options);
export const text = (form: FormData, name: string) => String(form.get(name) ?? '').trim();
