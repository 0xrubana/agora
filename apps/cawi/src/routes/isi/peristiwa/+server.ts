import { forward } from '#lib/server/forward.ts';

export const POST = ({ locals, request }) => forward(locals, request, '/cawi/v1/events');
