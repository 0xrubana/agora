import createClient from 'openapi-fetch';
import type { components, paths } from './schema.d.ts';

export type Schemas = components['schemas'];

export const createApiClient = (baseUrl: string, token?: string, extra: Record<string, string> = {}) =>
	createClient<paths>({
		baseUrl,
		headers: token ? { ...extra, Authorization: `Bearer ${token}` } : extra
	});

export type ApiClient = ReturnType<typeof createApiClient>;
