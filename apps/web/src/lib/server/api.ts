import { error, fail, redirect, type ActionFailure } from '@sveltejs/kit';

type Result<T> = { data?: T; error?: unknown; response: Response };

/** Pesan galat dari API; selain bentuk baku, pakai pesan umum. */
export function messageOf(result: Result<unknown>): string {
	const body = result.error;
	if (body && typeof body === 'object' && 'message' in body && typeof body.message === 'string') {
		return body.message;
	}
	return 'Permintaan tidak bisa diproses.';
}

/** Untuk `load`: kembalikan isi, atau tampilkan halaman galat. */
export function unwrap<T>(result: Result<T>): T {
	if (result.response.ok && result.data !== undefined) return result.data;
	if (result.response.status === 401) redirect(303, '/masuk');
	error(result.response.status, messageOf(result));
}

export type Reply = { ok?: string; error?: string };

/** Balasan aksi formulir: pesan berhasil, atau pesan galat dari API. */
export function reply(result: Result<unknown>, ok: string): Reply | ActionFailure<Reply> {
	if (result.response.status === 401) redirect(303, '/masuk');
	return result.response.ok ? { ok } : refuse(messageOf(result), result.response.status);
}

export const refuse = (error: string, status = 422) => fail<Reply>(status, { error });
