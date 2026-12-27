import { unwrap } from '#lib/server/api.ts';

export const load = async ({ locals }) => ({ campaigns: unwrap(await locals.api.GET('/v1/campaigns')) });
