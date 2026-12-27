<script lang="ts">
	import { page } from '$app/state';
	import PageHead from '#lib/components/PageHead.svelte';
	import { date } from '#lib/format.ts';
	import { staffRole } from '#lib/labels.ts';
	let { data } = $props();
	const l = $derived(data.letter);
</script>

<div class="print:hidden">
	<PageHead title="Surat tugas" back={{ href: `/kegiatan/${page.params.id}/petugas`, label: 'Petugas dan tim' }}>
		{#snippet actions()}<button class="btn btn-primary" onclick={() => print()}>Cetak</button>{/snippet}
	</PageHead>
</div>
<article class="mx-auto max-w-2xl rounded-xl border border-line bg-white p-8 sm:p-12 print:border-0 print:p-0">
	<h1 class="text-center">Surat tugas</h1>
	<p class="text-center">Nomor {l.letter_no}</p>
	<p class="mt-8">Yang bertanda di bawah ini menugaskan:</p>
	<dl class="mt-4 grid grid-cols-[9rem_1fr] gap-y-2">
		<dt>Nama</dt><dd class="font-bold">{l.worker_name}</dd>
		<dt>Kode petugas</dt><dd>{l.worker_code}</dd>
		<dt>Sebagai</dt><dd>{staffRole[l.role].label}</dd>
		<dt>Kegiatan</dt><dd>{l.campaign}</dd>
		<dt>Berlaku sampai</dt><dd>{date(l.valid_until)}</dd>
	</dl>
	<div class="mt-10 flex flex-wrap items-end justify-between gap-8">
		<div class="w-40">
			<!-- eslint-disable-next-line svelte/no-at-html-tags -- SVG buatan server kita sendiri -->
			<div class="[&_svg]:h-auto [&_svg]:w-full">{@html l.qr_svg}</div>
			<p class="mt-2 text-sm">Pindai untuk memastikan surat ini asli.</p>
		</div>
		<div class="w-52 text-center"><p>Penanggung jawab kegiatan</p><div class="h-24"></div><div class="border-t border-ink"></div></div>
	</div>
</article>
