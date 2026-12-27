<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import EntryShell from '#lib/components/EntryShell.svelte';
	import Field from '#lib/components/Field.svelte';
	let { form } = $props();
</script>

<EntryShell title="Masuk ke AGORA">
	<Alert error={form?.error} />
	<form method="post" class="grid gap-5" {@attach enhance()}>
		<Field label="Email" id="email" name="email" type="email" required autocomplete="username" value={form?.email ?? ''} />
		<Field label="Kata sandi" id="password" name="password" type="password" required autocomplete="current-password" />
		<button class="btn btn-primary">Masuk</button>
	</form>
	<p class="hint mt-6">Lupa kata sandi? Minta admin sistem untuk mengatur ulang.</p>
</EntryShell>
