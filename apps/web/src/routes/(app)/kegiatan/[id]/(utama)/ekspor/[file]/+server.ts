import { error } from '@sveltejs/kit';

export const GET = async ({ locals, params }) => {
	const response = await locals.raw(`/v1/campaigns/${params.id}/exports/${params.file}/file`);
	if (!response.ok) error(response.status, 'The export file cannot be downloaded.');
	return new Response(response.body, {
		headers: { 'Content-Type': 'application/zip', 'Content-Disposition': `attachment; filename="agora-${params.file.slice(-8)}.zip"` }
	});
};
