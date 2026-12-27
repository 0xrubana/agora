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

/** Kosong menjadi null, supaya API membedakannya dari teks. */
export const optional = (form: FormData, name: string) => text(form, name).trim() || null;

export const integer = (form: FormData, name: string) => Math.trunc(Number(text(form, name))) || 0;

/** Awalan kode wilayah, dipisah koma, spasi, atau baris baru. */
export const codes = (form: FormData, name: string) => text(form, name).split(/[\s,;]+/).filter(Boolean);

/** Berkas teks; Excel di Windows sering menyimpan CSV dalam Windows-1252. */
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

/** Tanggal di formulir berarti akhir hari itu di WIB. */
export const endOfDay = (day: string) => `${day}T23:59:59+07:00`;
