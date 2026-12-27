import { forward } from '#lib/server/forward.ts';

export const GET = ({ locals, request, params }) => forward(locals, request, `/cawi/v1/media/${params.media}`);
export const PUT = GET;
