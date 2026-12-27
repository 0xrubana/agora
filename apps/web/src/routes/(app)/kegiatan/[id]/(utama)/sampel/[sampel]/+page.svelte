<script lang="ts">
	import Badge from '#lib/components/Badge.svelte';
	import { num } from '#lib/format.ts';
	import { method, pickStatus } from '#lib/labels.ts';
	let { data } = $props();
	const SHOWN = 500;
	const csv = $derived(
		'\ufeffurutan;kode;wilayah;strata;status;peluang;penimbang\n' +
			data.units.map((u) => [u.position, u.code, u.region_code, u.stratum, u.status, u.probability, u.weight].join(';').replaceAll('.', ',')).join('\n')
	);
	function download() {
		const link = document.createElement('a');
		link.href = URL.createObjectURL(new Blob([csv], { type: 'text/csv' }));
		link.download = `${data.draw.name}.csv`;
		link.click();
		URL.revokeObjectURL(link.href);
	}
</script>

<div class="mb-4 flex flex-wrap items-end justify-between gap-3">
	<div><h2>{data.draw.name}</h2><p class="hint">{method[data.draw.method].label}, benih {data.draw.seed}, algoritma {data.draw.algorithm}</p></div>
	<div class="flex gap-2"><a class="btn" href="/kegiatan/{data.campaign.id}/sampel">Kembali</a><button class="btn" onclick={download}>Unduh CSV</button></div>
</div>
<div class="table-wrap">
	<table class="table">
		<thead><tr><th class="num">Urutan</th><th>Kode</th><th>Wilayah</th><th>Strata</th><th>Status</th><th class="num">Peluang</th><th class="num">Penimbang</th></tr></thead>
		<tbody>
			{#each data.units.slice(0, SHOWN) as u (u.position)}
				<tr><td class="num">{u.position}</td><td class="font-semibold">{u.code}</td><td>{u.region_code}</td><td>{u.stratum}</td><td><Badge of={pickStatus[u.status]} /></td><td class="num">{u.probability.toLocaleString('id-ID', { maximumFractionDigits: 4 })}</td><td class="num">{num(u.weight)}</td></tr>
			{/each}
		</tbody>
	</table>
</div>
{#if data.units.length > SHOWN}<p class="hint mt-3">Menampilkan {SHOWN} dari {num(data.units.length)} baris. Unduh CSV untuk melihat semuanya.</p>{/if}
