<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import TemporaryPassword from '#lib/components/TemporaryPassword.svelte';
	import UserFields from '#lib/components/UserFields.svelte';
	let { form } = $props();
	const created = $derived(form && 'created' in form ? form.created : undefined);
	const failed = $derived(form && 'error' in form ? form : undefined);
</script>

<PageHead title={created ? 'Pengguna dibuat' : 'Tambah pengguna'} back={{ href: '/pengguna', label: 'Pengguna' }} />
{#if created}
	<TemporaryPassword name={created.user.name} email={created.user.email} password={created.temporary_password} />
	<div class="flex gap-2">
		<a class="btn btn-primary" href="/pengguna">Selesai</a>
		<a class="btn" href="/pengguna/baru" data-sveltekit-reload>Tambah lagi</a>
	</div>
{:else}
	<Alert error={failed?.error} />
	<form method="post" class="card grid max-w-3xl gap-6" {@attach enhance()}>
		<UserFields isNew user={failed?.values ?? { name: '', email: '', active: true, roles: [] }} />
		<div><button class="btn btn-primary">Buat akun</button></div>
	</form>
{/if}
