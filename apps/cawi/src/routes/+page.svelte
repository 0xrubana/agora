<script lang="ts">
	import { enhance } from '$app/forms';
	import Field from '#lib/Field.svelte';
	let { data, form } = $props();
	const code = $derived(form && 'code' in form ? form.code : '');
	const error = $derived(form && 'error' in form ? form.error : undefined);
</script>

<svelte:head><title>Isi kuesioner | AGORA</title></svelte:head>
<h1 class="text-3xl">Isi kuesioner</h1>
<p class="mt-2 text-muted">Masukkan kode akses dari surat atau email undangan Anda.</p>
{#if data.signedIn}<p class="alert mt-5">Ada isian yang sedang dibuka di perangkat ini. <a class="link" href="/isi">Lanjutkan mengisi</a></p>{/if}
{#if error}<p class="alert alert-danger mt-5" role="alert">{error}</p>{/if}

<form method="post" action="?/enter" class="card mt-5 grid gap-5" {@attach enhance(() => ({ update }) => update({ reset: false }))}>
	{#if code}
		<input type="hidden" name="code" value={code} />
		<p>Isian ini sudah pernah dibuka. Masukkan kode pribadi yang Anda catat saat pertama kali mengisi.</p>
		<Field label="Kode pribadi" name="resume_code" required autocomplete="off" autocapitalize="characters" spellcheck="false" />
	{:else}
		<Field label="Kode akses" name="code" required autocomplete="off" autocapitalize="characters" spellcheck="false" />
	{/if}
	<button class="btn btn-primary min-h-12 text-base">Mulai mengisi</button>
</form>

{#if !code}
	<details class="mt-6">
		<summary class="font-semibold text-teal">Saya sudah pernah mulai mengisi</summary>
		<form method="post" action="?/resume" class="card mt-3 grid gap-5" {@attach enhance()}>
			<Field label="Kode pribadi" name="resume" required autocomplete="off" autocapitalize="characters" spellcheck="false" hint="Kode yang ditampilkan saat Anda pertama kali mengisi." />
			<button class="btn min-h-12 text-base">Lanjutkan mengisi</button>
		</form>
	</details>
{/if}
