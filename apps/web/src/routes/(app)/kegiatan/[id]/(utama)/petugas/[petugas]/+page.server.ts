import { AGORA_CAWI_URL } from '$app/env/private';
import { unwrap } from '#lib/server/api.ts';

export const load = async ({ locals, params }) => ({
	letter: unwrap(
		await locals.api.GET('/v1/campaigns/{id}/staff/{worker}/letter', {
			params: { path: { id: params.id, worker: params.petugas }, query: { base_url: AGORA_CAWI_URL } }
		})
	)
});
