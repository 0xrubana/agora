<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import TemporaryPassword from '#lib/components/TemporaryPassword.svelte';
	import UserFields from '#lib/components/UserFields.svelte';
	import Scopes from './Scopes.svelte';
	let { data, form } = $props();
	const reset = $derived(form && 'reset' in form ? form.reset : undefined);
	const values = $derived(form && 'values' in form ? form.values : undefined);
</script>

<PageHead title={data.user.name} back={{ href: '/pengguna', label: 'Pengguna' }} />
<div class="max-w-3xl">
	<Alert error={form && 'error' in form ? form.error : null} ok={form && 'saved' in form ? 'Perubahan disimpan.' : form && 'ok' in form ? form.ok : null} />
	{#if reset}<TemporaryPassword name={reset.user.name} email={reset.user.email} password={reset.temporary_password} />{/if}

	<form method="post" action="?/save" class="card grid gap-6" {@attach enhance(() => ({ update }) => update({ reset: false }))}>
		<UserFields user={values ?? data.user} />
		<div><button class="btn btn-primary">Simpan perubahan</button></div>
	</form>

	{#if !data.user.roles.includes('superadmin')}<Scopes scopes={data.scopes} roles={data.user.roles} campaigns={data.campaigns} />{/if}

	{#if data.user.id === data.me.id}
		<p class="mt-5">Ini akun Anda sendiri. <a class="link" href="/ganti-sandi">Ganti kata sandi</a></p>
	{:else}
		<form method="post" action="?/reset" class="card mt-5 grid gap-4" {@attach enhance()}>
			<div>
				<h2>Lupa kata sandi</h2>
				<p class="mt-1 text-muted">Kata sandi lama langsung tidak berlaku dan pengguna keluar dari semua perangkat.</p>
			</div>
			<div><button class="btn">Atur ulang kata sandi</button></div>
		</form>
	{/if}
</div>
