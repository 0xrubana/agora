import type { ApiClient } from '@agora/api-client';

declare global {
	namespace App {
		interface Locals {
			api: ApiClient;
			signedIn: boolean;
			/** Memanggil API langsung atas nama responden, untuk berkas. */
			raw: (path: string, init?: RequestInit) => Promise<Response>;
		}
	}
}
export {};
