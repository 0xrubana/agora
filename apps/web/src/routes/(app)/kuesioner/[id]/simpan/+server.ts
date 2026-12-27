import { json } from '@sveltejs/kit';
import { messageOf } from '#lib/server/api.ts';

// Dipanggil editor setiap kali berhenti mengetik. Isinya diperiksa oleh API.
export const PUT = async ({ request, locals, params }) => {
	const { number, source, revision } = await request.json();
	const result = await locals.api.PUT('/v1/forms/{id}/versions/{number}', {
		params: { path: { id: params.id, number } },
		body: { source, revision }
	});
	if (!result.data) return json({ message: messageOf(result) }, { status: result.response.status });
	return json(result.data);
};
