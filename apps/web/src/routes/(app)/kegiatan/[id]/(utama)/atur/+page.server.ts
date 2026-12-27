import { reply } from '#lib/server/api.ts';
import { codes, text } from '#lib/server/form.ts';

export const actions = {
	default: async ({ request, locals, params }) => {
		const form = await request.formData();
		const limit = (name: string) => Number(text(form, name));
		const result = await locals.api.PUT('/v1/campaigns/{id}', {
			params: { path: { id: params.id } },
			body: {
				name: text(form, 'name'),
				notes: text(form, 'notes'),
				starts_on: text(form, 'starts_on'),
				ends_on: text(form, 'ends_on'),
				regions: codes(form, 'regions'),
				thresholds: {
					behind_pct: limit('behind_pct'),
					silent_hours: limit('silent_hours'),
					distance_m: limit('distance_m'),
					nonresponse_ratio: limit('nonresponse_ratio'),
					returned_pct: limit('returned_pct'),
					queue_days: limit('queue_days'),
					fast_percentile: limit('fast_percentile')
				}
			}
		});
		return reply(result, 'Pengaturan disimpan.');
	}
};
