import type { Schemas } from '@agora/api-client';
import { ROLES } from '#lib/roles.ts';

export const text = (form: FormData, name: string) => {
	const value = form.get(name);
	return typeof value === 'string' ? value : '';
};

export function readUser(form: FormData): Schemas['UpdateUser'] {
	const chosen = form.getAll('roles');
	return {
		name: text(form, 'name'),
		email: text(form, 'email'),
		active: form.has('active'),
		roles: ROLES.map((r) => r.id).filter((id) => chosen.includes(id))
	};
}

/** Empty becomes null, so that the API can tell it apart from text. */
export const optional = (form: FormData, name: string) => text(form, name).trim() || null;

export const integer = (form: FormData, name: string) => Math.trunc(Number(text(form, name))) || 0;

/** Region code prefixes, separated by commas, spaces, or line breaks. */
export const codes = (form: FormData, name: string) => text(form, name).split(/[\s,;]+/).filter(Boolean);

/** Text file; Excel on Windows often saves CSV as Windows-1252. */
export async function file(form: FormData, name = 'file'): Promise<string> {
	const value = form.get(name);
	if (!(value instanceof File) || !value.size) return '';
	const bytes = await value.arrayBuffer();
	try {
		return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
	} catch {
		return new TextDecoder('windows-1252').decode(bytes);
	}
}

/** A date in a form means the end of that day in Western Indonesia Time. */
export const endOfDay = (day: string) => `${day}T23:59:59+07:00`;
