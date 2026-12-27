import { forward } from '#lib/server/document.ts';

export const GET = ({ locals, request, params }) => forward(locals, request, `/v1/responses/${params.id}/events`);
export const POST = GET;
