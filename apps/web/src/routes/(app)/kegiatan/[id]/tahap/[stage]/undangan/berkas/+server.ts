import { AGORA_CAWI_URL } from '$app/env/private';
import { unwrap } from '#lib/server/api.ts';

/** Excel may execute cells that start with a formula character, so they get a leading quote. */
const cell = (value: string) => `"${(/^[=+\-@\t\r]/.test(value) ? `'${value}` : value).replaceAll('"', '""')}"`;

export const GET = async ({ locals, params }) => {
	const rows = unwrap(await locals.api.GET('/v1/stages/{id}/invitations', { params: { path: { id: params.stage } } }));
	const lines = [
		['kode_unit', 'nama', 'alamat', 'kode_wilayah', 'tautan', 'kode_akses', 'berlaku_sampai'],
		...rows.map((r) => [r.unit_code, r.name, r.address, r.region_code, `${AGORA_CAWI_URL}/u/${r.token}`, r.code, r.expires_at.slice(0, 10)])
	];
	return new Response('\ufeff' + lines.map((l) => l.map(cell).join(';')).join('\r\n'), {
		headers: { 'Content-Type': 'text/csv; charset=utf-8', 'Content-Disposition': 'attachment; filename="undangan.csv"' }
	});
};
