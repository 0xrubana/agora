import { error, fail, redirect, type ActionFailure } from '@sveltejs/kit';

type Result<T> = { data?: T; error?: unknown; response: Response };

/** Error message from the API; anything not in the standard shape gets a general message. */
export function messageOf(result: Result<unknown>): string {
	const body = result.error;
	if (body && typeof body === 'object' && 'message' in body && typeof body.message === 'string') {
		return body.message;
	}
	return 'The request cannot be processed.';
}

/** For `load`: returns the contents, or shows the error page. */
export function unwrap<T>(result: Result<T>): T {
	if (result.response.ok && result.data !== undefined) return result.data;
	if (result.response.status === 401) redirect(303, '/masuk');
	error(result.response.status, messageOf(result));
}

export type Reply = { ok?: string; error?: string };

/** Reply of a form action: a success message, or the error message from the API. */
export function reply(result: Result<unknown>, ok: string): Reply | ActionFailure<Reply> {
	if (result.response.status === 401) redirect(303, '/masuk');
	return result.response.ok ? { ok } : refuse(messageOf(result), result.response.status);
}

export const refuse = (error: string, status = 422) => fail<Reply>(status, { error });
