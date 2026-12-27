<script lang="ts">
	import { page } from '$app/state';
	import Alert from '#lib/components/Alert.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import Pager from '#lib/components/Pager.svelte';
	import { date, num } from '#lib/format.ts';
	import { blockStatus, docStatus } from '#lib/labels.ts';
	let { data } = $props();
	const FILTERS = [
		{ id: '', label: 'Semua' },
		{ id: 'dikembalikan', label: 'Perlu diperbaiki' },
		{ id: 'ditugaskan', label: 'Belum dikerjakan' },
		{ id: 'dikerjakan', label: 'Sedang dikerjakan' },
		{ id: 'terkirim', label: 'Terkirim' }
	];
</script>

<PageHead title="Tugas saya" />
<Alert ok={page.url.searchParams.has('terkirim') ? 'Isian terkirim dan menunggu diperiksa pengawas.' : null} />
{#if data.blocks.length}
	<section class="mb-8">
		<h2 class="mb-3">Listing blok sensus</h2>
		<ul class="grid gap-3 sm:grid-cols-2">
			{#each data.blocks as b (b.stage_id + b.region_code)}
				<li><a class="card flex items-start justify-between gap-3 transition-colors hover:border-teal" href="/blok/{b.stage_id}/{b.region_code}"><span><strong>{b.name}</strong><br /><span class="hint">{num(b.units)} unit{b.deadline ? `, paling lambat ${date(b.deadline)}` : ''}</span></span><Badge of={blockStatus[b.status]} /></a></li>
			{/each}
		</ul>
	</section>
{/if}
<section>
	{#if data.blocks.length}<h2 class="mb-3">Wawancara</h2>{/if}
	<nav class="mb-4 flex flex-wrap gap-2" aria-label="Saring tugas">
		{#each FILTERS as f (f.id)}<a class={['btn', data.wanted === f.id && 'btn-on']} aria-current={data.wanted === f.id ? 'true' : undefined} href={f.id ? `?status=${f.id}` : '/tugas'}>{f.label}</a>{/each}
	</nav>
	{#if data.rows.items.length}
		<ul class="grid gap-3">
			{#each data.rows.items as d (d.id)}
				<li>
					<a class="card flex flex-wrap items-start justify-between gap-x-6 gap-y-2 transition-colors hover:border-teal" href="/dokumen/{d.id}">
						<span class="min-w-0"><strong>{d.unit_name || d.unit_code || 'Tanpa nama'}</strong>{#if d.kind === 'ulang'}<span class="badge badge-info ml-2">Wawancara ulang</span>{/if}<br /><span class="hint">{d.unit_address}</span></span>
						<span class="flex items-center gap-4">{#if d.deadline}<span class="hint">Paling lambat {date(d.deadline)}</span>{/if}<Badge of={docStatus[d.status]} /></span>
					</a>
				</li>
			{/each}
		</ul>
		<Pager total={data.rows.total} size={data.rows.page_size} what="tugas" />
	{:else}<Empty title={data.wanted ? 'Tidak ada tugas di sini' : 'Belum ada tugas wawancara'}>{data.wanted ? '' : 'Tugas muncul setelah pengawas atau manajer membagikannya.'}</Empty>{/if}
</section>
