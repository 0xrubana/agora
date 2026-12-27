import { redirect } from '@sveltejs/kit';
import { reply, unwrap } from '#lib/server/api.ts';
import { optional, text } from '#lib/server/form.ts';

export const load = async ({ locals }) => ({ campaigns: unwrap(await locals.api.GET('/v1/campaigns')) });

export const actions = {
	default: async ({ request, locals }) => {
		const form = await request.formData();
		const result = await locals.api.POST('/v1/campaigns', {
			body: {
				code: text(form, 'code'),
				name: text(form, 'name'),
				kind: text(form, 'kind') === 'sensus' ? 'sensus' : 'survei',
				starts_on: text(form, 'starts_on'),
				ends_on: text(form, 'ends_on'),
				copy_from: optional(form, 'copy_from')
			}
		});
		if (result.data) redirect(303, `/kegiatan/${result.data.id}`);
		return reply(result, '');
	}
};
