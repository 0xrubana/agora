<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import EntryShell from '#lib/components/EntryShell.svelte';
	import Field from '#lib/components/Field.svelte';
	let { data, form } = $props();
	const codes = $derived(form && 'codes' in form ? form.codes : undefined);
</script>

<EntryShell title={codes ? 'Simpan kode pemulihan' : 'Aktifkan autentikasi dua faktor'}>
	{#if codes}
		<p class="mb-4">Autentikasi dua faktor sudah aktif. Simpan kode ini di tempat aman. Setiap kode bisa dipakai sekali bila ponsel Anda hilang, dan tidak akan ditampilkan lagi.</p>
		<ul class="card grid grid-cols-2 gap-2 text-lg font-semibold tabular-nums select-all">
			{#each codes as code (code)}<li>{code}</li>{/each}
		</ul>
		<a class="btn btn-primary mt-6 w-full" href="/">Sudah saya simpan</a>
	{:else if data.setup}
		{#if data.required}<p class="alert mb-5">Organisasi Anda mewajibkan autentikasi dua faktor.</p>{/if}
		<Alert error={form && 'error' in form ? form.error : null} />
		<ol class="grid list-decimal gap-5 pl-5">
			<li>Pasang aplikasi autentikator di ponsel, misalnya Google Authenticator atau Aegis.</li>
			<li>
				Pindai kode ini dengan aplikasi tersebut.
				<!-- eslint-disable-next-line svelte/no-at-html-tags -- SVG buatan server kita sendiri -->
				<div class="mt-3 w-48 rounded-lg border border-line bg-white p-2 [&_svg]:h-auto [&_svg]:w-full">{@html data.setup.qr_svg}</div>
				<details class="mt-2"><summary class="text-sm font-semibold text-teal">Tidak bisa memindai</summary>
					<p class="hint mt-1">Ketik kunci ini di aplikasi: <strong class="break-all text-ink select-all">{data.setup.secret}</strong></p>
				</details>
			</li>
			<li>
				<form method="post" class="grid gap-4" {@attach enhance(() => ({ update }) => update({ invalidateAll: false }))}>
					<Field label="Ketik kode enam angka yang muncul" name="code" required autocomplete="one-time-code" inputmode="numeric" maxlength={6} />
					<button class="btn btn-primary">Aktifkan</button>
				</form>
			</li>
		</ol>
		{#if data.required}<form method="post" action="/keluar" class="mt-6"><button class="link">Keluar</button></form>
		{:else}<a class="link mt-6 inline-block" href="/akun">Nanti saja</a>{/if}
	{:else}
		<p class="mb-5">Autentikasi dua faktor akun Anda sudah aktif.</p>
		<a class="btn" href="/akun">Kembali ke akun</a>
	{/if}
</EntryShell>
