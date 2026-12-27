import { reply, unwrap } from '#lib/server/api.ts';
import { file, integer, optional, text } from '#lib/server/form.ts';
import type { Schemas } from '@agora/api-client';

export const load = async ({ locals, params }) => {
	const path = { params: { path: { id: params.id } } };
	const manager = locals.user?.roles.includes('manajer_kegiatan');
	const [staff, teams, workers] = await Promise.all([
		locals.api.GET('/v1/campaigns/{id}/staff', path),
		locals.api.GET('/v1/campaigns/{id}/teams', path),
		manager ? locals.api.GET('/v1/workers') : null
	]);
	return { staff: unwrap(staff), teams: unwrap(teams), workers: workers ? unwrap(workers) : [] };
};

const STATUSES: Schemas['EngagementStatus'][] = ['calon', 'diterima', 'ditolak', 'berhenti'];

export const actions = {
	staff: async ({ request, locals, params }) => {
		const form = await request.formData();
		const chosen = form.getAll('worker').map(String);
		let last;
		for (const worker of chosen) {
			last = await locals.api.PUT('/v1/campaigns/{id}/staff/{worker}', {
				params: { path: { id: params.id, worker } },
				body: {
					role: text(form, 'role') === 'pengawas' ? 'pengawas' : 'petugas',
					status: STATUSES.find((s) => s === text(form, 'status')) ?? 'calon',
					contract_no: text(form, 'contract_no'),
					letter_no: text(form, 'letter_no'),
					letter_until: optional(form, 'letter_until')
				}
			});
			if (!last.response.ok) break;
		}
		return last ? reply(last, 'Petugas kegiatan disimpan.') : { error: 'Pilih paling sedikit satu petugas.' };
	},
	training: async ({ request, locals, params }) => {
		const csv = await file(await request.formData());
		const result = await locals.api.POST('/v1/campaigns/{id}/training', { params: { path: { id: params.id } }, body: { csv } });
		return reply(result, `${result.data?.added} nilai pelatihan disimpan.`);
	},
	team: async ({ request, locals, params }) => {
		const form = await request.formData();
		const team = text(form, 'id');
		const body = {
			name: text(form, 'name'),
			supervisor_id: text(form, 'supervisor_id'),
			max_members: integer(form, 'max_members'),
			members: form.getAll('members').map(String)
		};
		const result = team
			? await locals.api.PUT('/v1/campaigns/{id}/teams/{team}', { params: { path: { id: params.id, team } }, body })
			: await locals.api.POST('/v1/campaigns/{id}/teams', { params: { path: { id: params.id } }, body });
		return reply(result, 'Tim disimpan.');
	},
	remove: async ({ request, locals, params }) => {
		const team = text(await request.formData(), 'id');
		return reply(await locals.api.DELETE('/v1/campaigns/{id}/teams/{team}', { params: { path: { id: params.id, team } } }), 'Tim dibubarkan.');
	}
};
