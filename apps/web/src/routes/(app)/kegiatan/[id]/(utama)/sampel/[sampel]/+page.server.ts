import { error } from '@sveltejs/kit';
import { unwrap } from '#lib/server/api.ts';

export const load = async ({ locals, params }) => {
	const [samples, units] = await Promise.all([
		locals.api.GET('/v1/campaigns/{id}/samples', { params: { path: { id: params.id } } }),
		locals.api.GET('/v1/campaigns/{id}/samples/{draw}/units', { params: { path: { id: params.id, draw: params.sampel } } })
	]);
	const draw = unwrap(samples).find((s) => s.id === params.sampel);
	if (!draw) error(404, 'Sampel tidak ditemukan.');
	return { draw, units: unwrap(units) };
};
