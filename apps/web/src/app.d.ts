import type { ApiClient, Schemas } from '@agora/api-client';

declare global {
	namespace App {
		interface Locals {
			api: ApiClient;
			user: Schemas['Me'] | null;
			/** Calls the API directly, for files and streams. */
			raw: (path: string, init?: RequestInit) => Promise<Response>;
		}
	}
}
export {};
