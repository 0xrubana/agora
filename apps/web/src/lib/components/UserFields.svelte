<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import { page } from '$app/state';
	import { ROLES } from '#lib/roles.ts';
	import Field from './Field.svelte';

	let { user, isNew = false }: { user: Schemas['UpdateUser']; isNew?: boolean } = $props();
	// Hanya superadmin yang bisa memberikan peran superadmin.
	const roles = $derived(ROLES.filter((r) => r.id !== 'superadmin' || page.data.me?.roles.includes('superadmin')));
</script>

{#snippet option(label: string, hint: string)}
	<span class="grid"><span class="font-medium">{label}</span><span class="hint">{hint}</span></span>
{/snippet}

<div class="grid gap-5 sm:grid-cols-2">
	<Field label="Nama" id="name" name="name" required maxlength={120} autocomplete="off" value={user.name} />
	<Field label="Email" id="email" name="email" type="email" required maxlength={254} autocomplete="off" value={user.email} hint="Dipakai untuk masuk." />
</div>
<fieldset>
	<legend class="label mb-1">Peran</legend>
	<div class="grid gap-x-6 sm:grid-cols-2">
		{#each roles as role (role.id)}
			<label class="choice py-1.5">
				<input type="checkbox" name="roles" value={role.id} checked={user.roles.includes(role.id)} />
				{@render option(role.label, role.task)}
			</label>
		{/each}
	</div>
</fieldset>
{#if !isNew}
	<label class="choice border-t border-line pt-4">
		<input type="checkbox" name="active" checked={user.active} />
		{@render option('Akun aktif', 'Akun nonaktif langsung keluar dan tidak bisa masuk lagi.')}
	</label>
{/if}
