import type { ApiClient } from '@agora/api-client';

declare global {
	namespace App {
		interface Locals {
			api: ApiClient;
			signedIn: boolean;
			/** Calls the API directly on behalf of the respondent, for files. */
			raw: (path: string, init?: RequestInit) => Promise<Response>;
		}
	}
}
export {};
