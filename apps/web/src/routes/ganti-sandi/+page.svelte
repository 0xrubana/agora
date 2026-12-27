<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import EntryShell from '#lib/components/EntryShell.svelte';
	import Field from '#lib/components/Field.svelte';
	let { data, form } = $props();
</script>

<EntryShell title="Ganti kata sandi">
	<Alert error={form?.error} />
	{#if data.required && !form?.error}
		<p class="alert mb-4">Anda masih memakai kata sandi sementara. Buat kata sandi sendiri untuk melanjutkan.</p>
	{/if}
	<form method="post" class="grid gap-5" {@attach enhance()}>
		<Field label="Kata sandi saat ini" id="current" name="current" type="password" required autocomplete="current-password" />
		<Field label="Kata sandi baru" id="new" name="new" type="password" required minlength={10} autocomplete="new-password" hint="Minimal 10 karakter." />
		<Field label="Ulangi kata sandi baru" id="repeat" name="repeat" type="password" required autocomplete="new-password" />
		<button class="btn btn-primary">Simpan kata sandi</button>
	</form>
	{#if data.required}
		<form method="post" action="/keluar" class="mt-3 grid"><button class="btn">Keluar</button></form>
	{:else}
		<p class="mt-6"><a class="link" href="/">Batal</a></p>
	{/if}
</EntryShell>
