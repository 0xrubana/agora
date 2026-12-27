import { stage } from '#lib/server/campaign.ts';

export const load = ({ locals, params }) => stage(locals, params);
