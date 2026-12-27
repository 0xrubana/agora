import { error } from '@sveltejs/kit';

export const GET = async ({ locals, params }) => {
	const response = await locals.raw(`/v1/campaigns/${params.id}/exports/${params.berkas}/file`);
	if (!response.ok) error(response.status, 'Berkas ekspor tidak bisa diunduh.');
	return new Response(response.body, {
		headers: { 'Content-Type': 'application/zip', 'Content-Disposition': `attachment; filename="agora-${params.berkas.slice(-8)}.zip"` }
	});
};
