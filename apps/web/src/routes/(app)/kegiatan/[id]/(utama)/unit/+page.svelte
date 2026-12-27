<script lang="ts">
	import CsvField from '#lib/components/CsvField.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import Pager from '#lib/components/Pager.svelte';
	import { unitKind } from '#lib/labels.ts';
	let { data } = $props();
	const manager = $derived(data.me.roles.includes('manajer_kegiatan'));
</script>

<div class="mb-4 flex flex-wrap items-end justify-between gap-3">
	<form class="flex flex-wrap gap-2" role="search">
		<input class="input w-48" type="search" name="q" value={data.q} placeholder="Kode unit" aria-label="Kode unit" />
		<input class="input w-48" name="wilayah" value={data.region} placeholder="Awalan kode wilayah" aria-label="Awalan kode wilayah" inputmode="numeric" />
		<button class="btn">Cari</button>
	</form>
	{#if manager}
		<FormModal label="Unggah daftar unit" action="?/import" submit="Unggah" note="Unit adalah rumah tangga, usaha, atau orang yang didata. Untuk survei dengan tahap listing, daftar ini terisi dari lapangan.">
			<CsvField name="unit" sample={'kode;wilayah;nama;alamat;email;telepon;lintang;bujur;ukuran\nRT-001;3171010001;Siti Aminah;Jl. Mawar 1;siti@contoh.id;;-6,2261;106,8096;4\n'} note="Tiga kolom pertama wajib." />
		</FormModal>
	{/if}
</div>
{#if data.units.items.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Kode</th><th>Nama dan alamat</th><th>Jenis</th><th>Wilayah</th><th>Strata</th><th class="num">Ukuran</th></tr></thead>
			<tbody>
				{#each data.units.items as u (u.id)}
					<tr><td class="font-semibold">{u.code}</td><td>{u.identity.name}<br /><span class="hint">{u.identity.address}</span></td><td>{unitKind[u.kind].label}</td><td>{u.region_code}</td><td>{u.stratum}</td><td class="num">{u.size}</td></tr>
				{/each}
			</tbody>
		</table>
	</div>
	<Pager total={data.units.total} size={data.units.page_size} what="unit" />
{:else}
	<Empty title={data.q || data.region ? 'Tidak ada unit yang cocok' : 'Belum ada unit'}>{manager && !data.q && !data.region ? 'Unggah daftar unit, atau jalankan tahap listing agar petugas mendaftarnya di lapangan.' : ''}</Empty>
{/if}
