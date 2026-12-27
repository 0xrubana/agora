<script lang="ts">
	let { data } = $props();
	const l = $derived(data.letter);
	const day = new Intl.DateTimeFormat('id-ID', { dateStyle: 'long', timeZone: 'UTC' });
</script>

<svelte:head><title>Periksa surat tugas</title></svelte:head>
{#if l}
	<h1 class="text-3xl">Surat tugas ini sah</h1>
	<p class="mt-2 text-muted">Cocokkan nama di bawah dengan kartu identitas petugas yang datang.</p>
	<dl class="card mt-5 grid gap-4">
		<div><dt class="hint">Nama petugas</dt><dd class="text-xl font-bold">{l.worker_name}</dd></div>
		<div><dt class="hint">Kode petugas</dt><dd>{l.worker_code}</dd></div>
		<div><dt class="hint">Kegiatan</dt><dd>{l.campaign}</dd></div>
		<div><dt class="hint">Nomor surat</dt><dd>{l.letter_no}</dd></div>
		<div><dt class="hint">Berlaku sampai</dt><dd>{day.format(new Date(`${l.valid_until}T00:00:00Z`))}</dd></div>
	</dl>
{:else}
	<h1 class="text-3xl">Surat tugas tidak berlaku</h1>
	<p class="mt-3 max-w-prose">Suratnya tidak dikenal, sudah berakhir, atau dicabut. Jangan berikan data Anda, dan hubungi penyelenggara kegiatan.</p>
{/if}
