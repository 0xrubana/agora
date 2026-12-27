import { reply, unwrap } from '#lib/server/api.ts';
import { integer, optional, text } from '#lib/server/form.ts';
import type { Schemas } from '@agora/api-client';

export const load = async ({ locals, params, parent }) => {
	const path = { params: { path: { id: params.id } } };
	const { campaign } = await parent();
	const stages = campaign.stages.filter((s) => s.kind === 'pendataan');
	const [frames, samples, waiting, used] = await Promise.all([
		locals.api.GET('/v1/campaigns/{id}/frames', path),
		locals.api.GET('/v1/campaigns/{id}/samples', path),
		locals.user?.roles.includes('manajer_kegiatan') ? locals.api.GET('/v1/campaigns/{id}/replacements', path) : null,
		Promise.all(stages.map((s) => locals.api.GET('/v1/stages/{id}/sample', { params: { path: { id: s.id } } })))
	]);
	return {
		frames: unwrap(frames),
		samples: unwrap(samples),
		replacements: waiting ? unwrap(waiting) : [],
		stages: stages.map((s, i) => ({ ...s, draw: used[i]?.data?.draw_id ?? null }))
	};
};

const METHODS: Schemas['Method'][] = ['acak', 'sistematik', 'berstrata', 'pps_sistematik', 'dua_tahap'];

export const actions = {
	freeze: async ({ locals, params }) => {
		const result = await locals.api.POST('/v1/campaigns/{id}/frames', { params: { path: { id: params.id } } });
		return reply(result, `Kerangka versi ${result.data?.version} dibekukan dengan ${result.data?.units} unit.`);
	},
	draw: async ({ request, locals, params }) => {
		const form = await request.formData();
		const per_stratum: Record<string, number> = {};
		for (const line of text(form, 'per_stratum').split('\n').filter((l) => l.trim())) {
			const [name, count] = line.split(/[:=]/).map((x) => x.trim());
			if (!name || !Number(count)) return { error: `Baris "${line.trim()}" perlu berbentuk strata: jumlah.` };
			per_stratum[name] = Number(count);
		}
		const result = await locals.api.POST('/v1/campaigns/{id}/samples', {
			params: { path: { id: params.id } },
			body: {
				name: text(form, 'name'),
				target: text(form, 'target') === 'blok' ? 'blok' : 'unit',
				method: METHODS.find((m) => m === text(form, 'method')) ?? 'acak',
				frame_id: optional(form, 'frame_id'),
				parent_id: optional(form, 'parent_id'),
				n: integer(form, 'n'),
				reserve: integer(form, 'reserve'),
				per_stratum,
				seed: optional(form, 'seed')
			}
		});
		return reply(result, `Sampel ${result.data?.name} ditarik: ${result.data?.selected} terpilih, ${result.data?.reserves} cadangan.`);
	},
	use: async ({ request, locals }) => {
		const form = await request.formData();
		const result = await locals.api.PUT('/v1/stages/{id}/sample', {
			params: { path: { id: text(form, 'stage') } },
			body: { draw_id: text(form, 'draw') }
		});
		return reply(result, 'Sampel dipakai untuk tahap pendataan.');
	},
	replace: async ({ request, locals, params }) => {
		const form = await request.formData();
		const approve = text(form, 'approve') === 'ya';
		const result = await locals.api.POST('/v1/campaigns/{id}/replacements/{replacement}', {
			params: { path: { id: params.id, replacement: text(form, 'id') } },
			body: { approve }
		});
		return reply(result, approve ? 'Unit diganti dengan cadangan berikutnya. Bagikan unit penggantinya di halaman tahap.' : 'Penggantian ditolak.');
	}
};
