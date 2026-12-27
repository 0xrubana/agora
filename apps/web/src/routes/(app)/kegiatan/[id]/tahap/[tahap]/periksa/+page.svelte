<script lang="ts">
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Pager from '#lib/components/Pager.svelte';
	import { dateTime } from '#lib/format.ts';
	import { channel, docStatus, flagKind } from '#lib/labels.ts';
	let { data } = $props();
	const FILTERS = [
		{ id: 'terkirim', label: 'Menunggu diperiksa' },
		{ id: 'tanda', label: 'Bertanda' },
		{ id: 'dikembalikan', label: 'Dikembalikan' },
		{ id: 'disetujui', label: 'Disetujui' },
		{ id: 'tanpa_respons', label: 'Tanpa respons' },
		{ id: 'semua', label: 'Semua' }
	];
	const url = (id: string) => `?${new URLSearchParams({ status: id, ...(data.region && { wilayah: data.region }) })}`;
</script>

<div class="mb-4 flex flex-wrap items-end justify-between gap-4">
	<nav class="flex flex-wrap gap-2" aria-label="Saring dokumen">
		{#each FILTERS as f (f.id)}<a class={['btn', data.wanted === f.id && 'btn-on']} aria-current={data.wanted === f.id ? 'true' : undefined} href={url(f.id)}>{f.label}</a>{/each}
	</nav>
	{#if data.me.roles.includes('manajer_kegiatan') && data.wanted === 'disetujui' && data.rows.total}
		<ActionButton label="Jadikan final" action="?/finalize" ask="Jadikan semua dokumen yang disetujui final? Setelah itu hanya manajer yang bisa membukanya kembali." />
	{/if}
</div>
<form class="mb-4 flex max-w-md gap-2" role="search">
	<input type="hidden" name="status" value={data.wanted} />
	<input class="input" name="wilayah" value={data.region} placeholder="Awalan kode wilayah" aria-label="Awalan kode wilayah" inputmode="numeric" />
	<button class="btn">Saring</button>
</form>
{#if data.rows.items.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Unit</th><th>Wilayah</th><th>Pengisi</th><th>Status</th><th>Terkirim</th><th>Tanda</th></tr></thead>
			<tbody>
				{#each data.rows.items as d (d.id)}
					<tr>
						<td><a class="link" href="/dokumen/{d.id}">{d.unit_name || d.unit_code || 'Tanpa unit'}</a>{#if d.kind === 'ulang'}<span class="badge badge-info ml-2">Wawancara ulang</span>{/if}<br /><span class="hint">{d.unit_address ?? ''}</span></td>
						<td>{d.region_code}</td>
						<td>{d.holder_name ?? channel[d.channel].label}</td>
						<td><Badge of={docStatus[d.status]} />{#if !d.counted}<br /><span class="hint">Di luar estimasi</span>{/if}</td>
						<td class="whitespace-nowrap">{d.submitted_at ? dateTime(d.submitted_at) : ''}</td>
						<td class="max-w-56">{#each d.flags as f (f.id)}<span class="badge badge-notice mr-1 mb-1" title={f.detail}>{flagKind[f.kind].label}</span>{/each}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	<Pager total={data.rows.total} size={data.rows.page_size} what="dokumen" />
{:else}<Empty title={data.wanted === 'terkirim' ? 'Tidak ada dokumen yang menunggu' : 'Tidak ada dokumen di sini'} />{/if}
