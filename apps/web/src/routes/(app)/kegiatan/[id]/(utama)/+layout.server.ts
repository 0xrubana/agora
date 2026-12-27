import { campaign } from '#lib/server/campaign.ts';

export const load = async ({ locals, params }) => ({ campaign: await campaign(locals, params.id) });
