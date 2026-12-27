<script lang="ts">
	import { enhance } from '$app/forms';
	import Field from '#lib/Field.svelte';
	type State = {
		error?: string;
		step?: string;
		sent?: boolean;
		person?: { campaign: string; verification: 'tanpa' | 'email' | 'kode_wilayah' };
		values?: { name: string; address: string; email: string; region_code: string };
	};
	let { form } = $props();
	const s = $derived((form ?? {}) as State);
	const byEmail = $derived(s.person?.verification === 'email');
	// A code has to be requested before the form can be started.
	const ready = $derived(!byEmail || s.sent);
</script>

<svelte:head><title>{s.person?.campaign ?? 'Isi kuesioner'}</title></svelte:head>
<h1 class="text-3xl">{s.person?.campaign ?? 'Undangan mengisi kuesioner'}</h1>
{#if s.error}<p class="alert alert-danger mt-5" role="alert">{s.error}</p>{/if}

{#if s.person}
	<p class="mt-2 text-muted">Isi data diri dulu, lalu pertanyaannya terbuka.</p>
	<form method="post" action="?/start" class="card mt-5 grid gap-5" {@attach enhance(() => ({ update }) => update({ reset: false }))}>
		<input type="hidden" name="person" value={JSON.stringify(s.person)} />
		{#if s.sent}<input type="hidden" name="sent" value="1" />{/if}
		<div class="absolute -left-[9999px]" aria-hidden="true"><label>Situs web<input name="website" tabindex="-1" autocomplete="off" /></label></div>
		<Field label="Nama lengkap" name="name" required autocomplete="name" value={s.values?.name} />
		<Field label="Alamat" name="address" required autocomplete="street-address" value={s.values?.address} />
		{#if s.person.verification === 'kode_wilayah'}<Field label="Kode wilayah" name="region_code" required autocomplete="off" value={s.values?.region_code} hint="Tertulis di dekat tautan ini, misalnya pada spanduk atau selebaran." />{/if}
		{#if byEmail}
			<Field label="Email" name="email" type="email" required autocomplete="email" value={s.values?.email} hint={s.sent ? undefined : 'Kami mengirim kode ke alamat ini untuk memastikan Anda bisa menerimanya.'} />
			{#if s.sent}
				<Field label="Kode dari email" name="email_code" required inputmode="numeric" autocomplete="one-time-code" hint="Berlaku 15 menit. Periksa juga folder spam." />
				<button class="link w-fit" formaction="?/email" formnovalidate>Kirim ulang kode</button>
			{/if}
		{/if}
		{#if ready}<button class="btn btn-primary min-h-12 text-base">Mulai mengisi</button>
		{:else}<button class="btn btn-primary min-h-12 text-base" formaction="?/email">Kirim kode ke email</button>{/if}
	</form>
{:else}
	<form method="post" action="?/open" class="card mt-5 grid gap-5" {@attach enhance()}>
		{#if s.step === 'kode_pribadi'}
			<p>Undangan ini sudah pernah dibuka. Masukkan kode pribadi yang Anda catat saat pertama kali mengisi.</p>
			<Field label="Kode pribadi" name="resume_code" required autocomplete="off" autocapitalize="characters" spellcheck="false" hint="Hilang? Hubungi petugas atau penyelenggara untuk mendapat undangan baru." />
			<button class="btn btn-primary min-h-12 text-base">Lanjutkan mengisi</button>
		{:else}
			<ul class="grid list-disc gap-2 pl-5">
				<li>Jawaban tersimpan sendiri selagi Anda mengisi.</li>
				<li>Anda boleh berhenti dan melanjutkannya nanti dengan kode pribadi.</li>
				<li>Setelah selesai, kirim isian di bagian terakhir.</li>
			</ul>
			<button class="btn btn-primary min-h-12 text-base">Buka kuesioner</button>
		{/if}
	</form>
{/if}
