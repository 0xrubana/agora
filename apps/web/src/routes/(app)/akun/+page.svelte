<script lang="ts">
	import Alert from '#lib/components/Alert.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import { roleLabel } from '#lib/roles.ts';
	let { data, form } = $props();
</script>

<PageHead title="Akun saya" />
<div class="grid max-w-3xl gap-5">
	<Alert ok={form?.ok} />
	<section class="card">
		<h2>{data.me.name}</h2>
		<p class="text-muted">{data.me.email}</p>
		<p class="mt-2">{data.me.roles.map(roleLabel).join(', ') || 'Belum punya peran'}</p>
	</section>
	<section class="card flex flex-wrap items-center justify-between gap-4">
		<div><h2>Kata sandi</h2><p class="mt-1 text-muted">Menggantinya mengeluarkan Anda dari perangkat lain.</p></div>
		<a class="btn" href="/ganti-sandi">Ganti kata sandi</a>
	</section>
	<section class="card flex flex-wrap items-center justify-between gap-4">
		<div class="max-w-prose">
			<h2 class="flex items-center gap-3">Autentikasi dua faktor <Badge of={data.me.two_factor ? { label: 'Aktif', tone: 'badge-ok' } : { label: 'Belum aktif', tone: 'badge-notice' }} /></h2>
			<p class="mt-1 text-muted">Selain kata sandi, masuk juga memerlukan kode dari ponsel Anda. Akun tetap aman walau kata sandinya bocor.</p>
		</div>
		{#if data.me.two_factor}
			<FormModal label="Matikan" title="Matikan autentikasi dua faktor" action="?/disable" submit="Matikan" kind="btn btn-danger">
				<Field label="Kode dari aplikasi autentikator" name="code" required autocomplete="one-time-code" inputmode="numeric" maxlength={16} />
			</FormModal>
		{:else}<a class="btn btn-primary" href="/dua-faktor">Aktifkan</a>{/if}
	</section>
</div>
