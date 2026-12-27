import type { ApiClient, Schemas } from '@agora/api-client';

declare global {
	namespace App {
		interface Locals {
			api: ApiClient;
			user: Schemas['Me'] | null;
			/** Memanggil API langsung, untuk berkas dan aliran. */
			raw: (path: string, init?: RequestInit) => Promise<Response>;
		}
	}
}
export {};
