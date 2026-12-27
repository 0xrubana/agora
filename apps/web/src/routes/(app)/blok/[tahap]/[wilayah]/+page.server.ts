import type { Schemas } from '@agora/api-client';
import { reply, unwrap } from '#lib/server/api.ts';
import { integer, optional, text } from '#lib/server/form.ts';

const decimal = (form: FormData, name: string) => {
	const value = text(form, name).trim().replace(',', '.');
	return value ? Number(value) : null;
};
const identity = (form: FormData): Schemas['Identity'] => ({
	name: text(form, 'name'),
	address: text(form, 'address'),
	phone: text(form, 'phone'),
	email: text(form, 'email'),
	lat: decimal(form, 'lat'),
	lon: decimal(form, 'lon')
});
const saved = (result: { data?: Schemas['SavedUnit'] }, ok: string) =>
	result.data?.outside ? `${ok} Titiknya di luar batas blok, periksa lagi lokasinya.` : ok;

export const load = async ({ locals, params }) => {
	const [block, areas] = await Promise.all([
		locals.api.GET('/v1/stages/{id}/blocks/{region}', { params: { path: { id: params.tahap, region: params.wilayah } } }),
		locals.raw(`/v1/regions/areas?parent=${encodeURIComponent(params.wilayah)}`).then((r) => (r.ok ? r.json() : {}))
	]);
	return { block: unwrap(block), areas };
};

export const actions = {
	add: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/stages/{id}/units', {
			params: { path: { id: params.tahap } },
			body: {
				id: crypto.randomUUID(),
				region_code: params.wilayah,
				kind: text(form, 'kind') as Schemas['UnitKind'],
				parent_id: optional(form, 'parent_id'),
				size: integer(form, 'size') || 1,
				identity: identity(form)
			}
		});
		return reply(result, saved(result, `${result.data?.unit.code} ditambahkan.`));
	},
	edit: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.PUT('/v1/stages/{id}/units/{unit}', {
			params: { path: { id: params.tahap, unit: text(form, 'unit') } },
			body: { active: !form.has('remove'), revision: integer(form, 'revision') || 0, size: integer(form, 'size') || 1, identity: identity(form) }
		});
		return reply(result, form.has('remove') ? 'Unit dihapus dari daftar.' : saved(result, 'Perubahan disimpan.'));
	},
	status: async ({ request, locals, params }) => {
		const form = await request.formData();
		const status = text(form, 'status') as Schemas['BlockStatus'];
		const result = await locals.api.PUT('/v1/stages/{id}/blocks/{region}/status', {
			params: { path: { id: params.tahap, region: params.wilayah } },
			body: { status, note: text(form, 'note') }
		});
		return reply(result, { diajukan: 'Listing diajukan.', disahkan: 'Listing disahkan.', dikembalikan: 'Listing dikembalikan.' }[status as string] ?? 'Status disimpan.');
	},
	settle: async ({ request, locals, params }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/stages/{id}/duplicates', {
			params: { path: { id: params.tahap } },
			body: { unit_a: text(form, 'a'), unit_b: text(form, 'b'), remove: optional(form, 'remove') }
		});
		return reply(result, 'Keputusan disimpan.');
	}
};
