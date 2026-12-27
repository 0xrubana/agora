<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import { invalidateAll } from '$app/navigation';
	import CsvField from '#lib/components/CsvField.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import Progress from '#lib/components/Progress.svelte';
	import { dateTime, num, percent } from '#lib/format.ts';

	let {
		board,
		path,
		region,
		root,
		manager,
		ownTargets
	}: { board: Schemas['Dashboard']; path: Schemas['Region'][]; region: string; root: string; manager: boolean; ownTargets: boolean } = $props();

	const c = $derived(board.counts);
	const reached = $derived(percent(c.sent + c.nonresponse, c.target));
	const gap = $derived(Math.round(board.expected_pct - reached));
	const LEGEND = [
		{ key: 'approved', label: 'Disetujui', tone: 'bg-chart-done' },
		{ key: 'waiting', label: 'Menunggu diperiksa', tone: 'bg-chart-wait' },
		{ key: 'returned', label: 'Perlu diperbaiki', tone: 'bg-chart-back' },
		{ key: 'nonresponse', label: 'Tanpa respons', tone: 'bg-chart-none' }
	] as const;

	$effect(() => {
		const source = new EventSource(`${root}/aliran`);
		source.onmessage = () => invalidateAll();
		return () => source.close();
	});
</script>

{#if path.length}
	<nav class="mb-4 flex flex-wrap gap-x-2 text-sm" aria-label="Induk wilayah">
		<a class="link" href={root}>Semua wilayah</a>
		{#each path as r, i (r.code)}<span class="text-muted">/</span>{#if i === path.length - 1}<span class="font-semibold">{r.name}</span>{:else}<a class="link" href={`?wilayah=${r.code}`}>{r.name}</a>{/if}{/each}
	</nav>
{/if}

<div class="grid gap-5 lg:grid-cols-[3fr_2fr]">
	<section class="card">
		<div class="flex flex-wrap items-start justify-between gap-3">
			<div>
				<p class="text-5xl font-extrabold tracking-tight">{reached}%</p>
				<p class="mt-1">{num(c.sent + c.nonresponse)} dari {num(c.target)} selesai didata</p>
				<p class={['mt-1 text-sm', gap > 0 ? 'font-semibold text-danger' : 'text-muted']}>
					{gap > 0 ? `Tertinggal ${gap} poin persen dari jadwal` : 'Sesuai atau mendahului jadwal'}
				</p>
			</div>
			{#if manager}
				<FormModal label="Atur target" action="?/targets" submit="Simpan target" note={ownTargets ? 'Unggahan baru mengganti target yang lama.' : 'Tanpa target, jumlah unit dipakai sebagai target.'}>
					<CsvField name="target" sample={'kode;target\n3171;400\n3172;350\n'} note="Kode adalah kode wilayah." />
				</FormModal>
			{/if}
		</div>
		<div class="mt-6"><Progress counts={c} expected={board.expected_pct} name="Semua" /></div>
		<ul class="mt-4 grid grid-cols-2 gap-x-6 gap-y-2 text-sm">
			{#each LEGEND as l (l.key)}<li class="flex items-center gap-2"><span class={['size-3 rounded-sm', l.tone]}></span>{l.label}<strong class="ml-auto tabular-nums">{num(c[l.key])}</strong></li>{/each}
			<li class="flex items-center gap-2"><span class="size-3 rounded-sm bg-navy/8"></span>Sedang dikerjakan<strong class="ml-auto tabular-nums">{num(c.in_progress)}</strong></li>
			<li class="flex items-center gap-2"><span class="mx-1 h-3 w-0.5 bg-navy"></span>Seharusnya hari ini<strong class="ml-auto tabular-nums">{Math.round(board.expected_pct)}%</strong></li>
		</ul>
	</section>
	<section class="card">
		<h2>Perlu tindakan</h2>
		{#if board.alerts.length}
			<ul class="mt-3 grid max-h-80 gap-3 overflow-y-auto">
				{#each board.alerts as a, i (i)}
					<li class="border-l-4 border-amber pl-3">
						<p class="font-medium">{a.text}</p>
						<p class="hint">
							{a.next_step}
							{#if a.kind === 'antrean_lama'}<a class="link" href="{root}/periksa">Periksa dokumen</a>
							{:else if a.kind === 'belum_sinkron'}<a class="link" href="{root}/tugas">Alihkan tugas</a>
							{:else if a.kind === 'pola_isian'}<a class="link" href="{root}/mutu">Buka mutu</a>
							{:else if a.region_code && a.region_code !== region}<a class="link" href={`?wilayah=${a.region_code}`}>Buka wilayah</a>{/if}
						</p>
					</li>
				{/each}
			</ul>
		{:else}<p class="mt-2 text-muted">Tidak ada peringatan.</p>{/if}
	</section>
</div>

{#if board.regions.length}
	<section class="mt-8">
		<h2 class="mb-3">Per wilayah</h2>
		<div class="table-wrap">
			<table class="table">
				<thead><tr><th>Wilayah</th><th class="w-1/2">Kemajuan</th><th class="num">Selesai</th><th class="num">Target</th></tr></thead>
				<tbody>
					{#each board.regions as r (r.code)}
						<tr><td><a class="link" href={`?wilayah=${r.code}`}>{r.name}</a></td><td class="align-middle!"><Progress counts={r.counts} expected={board.expected_pct} name={r.name} /></td><td class="num">{num(r.counts.sent + r.counts.nonresponse)}</td><td class="num">{num(r.counts.target)}</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>
{/if}
<section class="mt-8">
	<h2 class="mb-3">Per petugas</h2>
	{#if board.workers.length}
		<div class="table-wrap">
			<table class="table">
				<thead><tr><th>Petugas</th><th class="w-2/5">Kemajuan</th><th class="num">Selesai</th><th class="num">Tugas</th><th class="num">Menit per dokumen</th><th>Kiriman terakhir</th></tr></thead>
				<tbody>
					{#each board.workers as w (w.user_id)}
						<tr><td class="font-semibold">{w.name}</td><td class="align-middle!"><Progress counts={w.counts} name={w.name} /></td><td class="num">{num(w.counts.sent + w.counts.nonresponse)}</td><td class="num">{num(w.counts.total)}</td><td class="num">{w.minutes == null ? '' : num(Math.round(w.minutes * 10) / 10)}</td><td class="whitespace-nowrap">{w.last_event ? dateTime(w.last_event) : 'Belum ada'}</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else}<Empty title="Belum ada tugas yang dibagikan" />{/if}
</section>
<p class="hint mt-4">Dihitung {dateTime(board.computed_at)}. Halaman ini memperbarui diri.</p>
