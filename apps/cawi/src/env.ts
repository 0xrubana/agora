import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
	AGORA_API_URL: {
		description: 'Alamat agora-api, dipanggil dari server SvelteKit',
		schema: (value: string | undefined): string => value || 'http://127.0.0.1:8080'
	}
});
