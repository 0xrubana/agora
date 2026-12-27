export const GET = async ({ locals, params, request }) => {
	const response = await locals.raw(`/v1/stages/${params.tahap}/dashboard/stream`, { signal: request.signal });
	return new Response(response.body, { status: response.status, headers: { 'Content-Type': response.headers.get('content-type') ?? 'text/plain' } });
};
