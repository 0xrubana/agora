import { fail, redirect } from '@sveltejs/kit';
import { messageOf, unwrap } from '#lib/server/api.ts';
import { text } from '#lib/server/form.ts';

export const load = async ({ locals, params, url }) => {
	const path = { id: params.id };
	const detail = unwrap(await locals.api.GET('/v1/forms/{id}', { params: { path } }));
	const wanted = Number(url.searchParams.get('versi'));
	const number = detail.versions.find((v) => v.number === wanted)?.number ?? detail.versions[0]!.number;
	const version = unwrap(
		await locals.api.GET('/v1/forms/{id}/versions/{number}', { params: { path: { ...path, number } } })
	);
	return { detail, version, wide: true };
};

export const actions = {
	publish: async ({ request, locals, params }) => {
		const form = await request.formData();
		const number = Number(text(form, 'number'));
		const result = await locals.api.POST('/v1/forms/{id}/versions/{number}/publish', {
			params: { path: { id: params.id, number } },
			body: { revision: Number(text(form, 'revision')) }
		});
		if (!result.data) return fail(result.response.status, { error: messageOf(result) });
		redirect(303, `/kuesioner/${params.id}?versi=${number}`);
	},
	revise: async ({ locals, params }) => {
		const result = await locals.api.POST('/v1/forms/{id}/versions', { params: { path: { id: params.id } } });
		if (!result.data) return fail(result.response.status, { error: messageOf(result) });
		redirect(303, `/kuesioner/${params.id}`);
	}
};
