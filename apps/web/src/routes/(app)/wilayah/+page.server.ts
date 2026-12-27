import { reply, unwrap } from '#lib/server/api.ts';
import { file, text } from '#lib/server/form.ts';

export const load = async ({ locals, url }) => {
	const parent = url.searchParams.get('kode') ?? '';
	const q = url.searchParams.get('q') ?? '';
	const query = { params: { query: { parent, q } } };
	const [regions, areas, references, history] = await Promise.all([
		locals.api.GET('/v1/regions', query),
		locals.api.GET('/v1/regions/areas', query),
		locals.api.GET('/v1/references'),
		parent ? locals.api.GET('/v1/regions/{code}/history', { params: { path: { code: parent } } }) : null
	]);
	return {
		parent,
		q,
		regions: unwrap(regions),
		areas: unwrap(areas),
		references: unwrap(references),
		history: history ? unwrap(history) : []
	};
};

export const actions = {
	import: async ({ request, locals }) => {
		const form = await request.formData();
		const body = { csv: await file(form), valid_from: text(form, 'valid_from') };
		const result = await locals.api.POST('/v1/regions/import', { body });
		const r = result.data;
		return reply(result, `${r?.added} wilayah baru, ${r?.changed} berubah, ${r?.unchanged} tetap.`);
	},
	areas: async ({ request, locals }) => {
		const geojson = await file(await request.formData());
		const result = await locals.api.POST('/v1/regions/areas', { body: { geojson } });
		const unknown = result.data?.unknown.length;
		return reply(result, `Batas ${result.data?.matched} wilayah disimpan.${unknown ? ` ${unknown} kode tidak dikenal dan dilewati.` : ''}`);
	},
	close: async ({ request, locals }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/regions/{code}/close', {
			params: { path: { code: text(form, 'code') } },
			body: { valid_to: text(form, 'valid_to') }
		});
		return reply(result, 'Wilayah ditutup.');
	},
	reference: async ({ request, locals }) => {
		const form = await request.formData();
		const result = await locals.api.PUT('/v1/references/{code}', {
			params: { path: { code: text(form, 'code') } },
			body: { title: text(form, 'title'), csv: await file(form) }
		});
		return reply(result, `Klasifikasi ${result.data?.title} disimpan, ${result.data?.items} kode.`);
	}
};
