import { error } from '@sveltejs/kit';
import { unwrap } from './api.ts';

export async function campaign(locals: App.Locals, id: string) {
	return unwrap(await locals.api.GET('/v1/campaigns/{id}', { params: { path: { id } } }));
}

export async function stage(locals: App.Locals, params: { id: string; stage: string }) {
	const found = await campaign(locals, params.id);
	const stage = found.stages.find((s) => s.id === params.stage);
	if (!stage) error(404, 'The stage was not found.');
	return { campaign: found, stage };
}

/** Field workers or supervisors accepted in this campaign. */
export async function crew(locals: App.Locals, id: string) {
	const staff = unwrap(await locals.api.GET('/v1/campaigns/{id}/staff', { params: { path: { id } } }));
	return staff
		.filter((s) => s.status === 'diterima' && s.role === 'petugas' && s.user_id)
		.map((s) => ({ id: s.user_id ?? '', name: `${s.name} (${s.code})` }));
}
