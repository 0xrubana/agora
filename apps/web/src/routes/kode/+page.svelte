<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import EntryShell from '#lib/components/EntryShell.svelte';
	import Field from '#lib/components/Field.svelte';
	let { form } = $props();
</script>

<EntryShell title="Masukkan kode">
	<p class="mb-5 text-muted">Buka aplikasi autentikator di ponsel Anda, lalu ketik kode enam angka untuk AGORA.</p>
	<Alert error={form?.error} />
	<form method="post" class="grid gap-5" {@attach enhance()}>
		<Field label="Kode" name="code" required autocomplete="one-time-code" autocapitalize="characters" spellcheck="false" maxlength={16} hint="Ponsel hilang? Pakai salah satu kode pemulihan." />
		<button class="btn btn-primary">Lanjut</button>
	</form>
	<form method="post" action="/keluar" class="mt-6"><button class="link">Masuk dengan akun lain</button></form>
</EntryShell>
