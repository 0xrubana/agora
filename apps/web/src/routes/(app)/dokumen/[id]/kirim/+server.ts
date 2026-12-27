import { forward } from '#lib/server/document.ts';

export const POST = ({ locals, request, params }) => forward(locals, request, `/v1/responses/${params.id}/submit`);
