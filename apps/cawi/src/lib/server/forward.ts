import { json } from '@sveltejs/kit';

/** Forwards one request to the API with its body, without reading it. */
export async function forward(locals: App.Locals, request: Request, path: string): Promise<Response> {
	const response = await locals
		.raw(path, {
			method: request.method,
			body: request.method === 'GET' ? undefined : await request.arrayBuffer(),
			headers: request.method === 'GET' ? {} : { 'Content-Type': request.headers.get('content-type') ?? 'application/json' }
		})
		.catch(() => null);
	if (!response) return json({ message: 'The AGORA server cannot be reached.' }, { status: 503 });
	return new Response(response.body, {
		status: response.status,
		headers: { 'Content-Type': response.headers.get('content-type') ?? 'application/json' }
	});
}
