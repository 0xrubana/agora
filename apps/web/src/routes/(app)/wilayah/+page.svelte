<script lang="ts">
	import { goto } from '$app/navigation';
	import Alert from '#lib/components/Alert.svelte';
	import AreaMap from '#lib/components/AreaMap.svelte';
	import CsvField from '#lib/components/CsvField.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import { date, dateTime, num } from '#lib/format.ts';
	import { regionLevel } from '#lib/labels.ts';
	let { data, form } = $props();
	const today = new Date().toISOString().slice(0, 10);
	const editor = $derived(data.me.roles.includes('admin_sistem'));
	const open = (code: string) => `/wilayah?kode=${code}`;
	const here = $derived(data.regions.path.at(-1));
</script>

<PageHead title={here?.name ?? 'Wilayah'} note={here ? `${regionLevel[here.level] ?? here.level}, kode ${here.code}` : 'Master wilayah dan klasifikasi yang dipakai semua kegiatan.'}>
	{#snippet actions()}
		{#if editor}
			{#if here}
				<FormModal label="Tutup wilayah" title={`Tutup ${here.name}`} action="?/close" submit="Tutup wilayah" kind="btn btn-danger" note="Dipakai saat wilayah dihapus atau dimekarkan. Kegiatan lama tetap memakai kode ini.">
					<input type="hidden" name="code" value={here.code} />
					<Field label="Hari terakhir berlaku" name="valid_to" type="date" required value={today} />
				</FormModal>
			{/if}
			<FormModal label="Unggah batas" title="Unggah batas wilayah" action="?/areas" submit="Unggah batas" note="Batas dipakai untuk memeriksa apakah titik listing berada di bloknya.">
				<div class="grid gap-1.5">
					<label class="label" for="geojson">Berkas GeoJSON</label>
					<input id="geojson" class="input py-2" type="file" name="file" accept=".geojson,.json" required />
					<p class="hint">Setiap poligon perlu properti <strong>kode</strong> yang sama dengan kode wilayah.</p>
				</div>
			</FormModal>
			<FormModal label="Unggah wilayah" action="?/import" submit="Unggah wilayah" kind="btn btn-primary">
				<CsvField name="wilayah" sample={'kode;nama;tingkat;strata;ukuran\n31;DKI Jakarta;provinsi;;\n3171;Jakarta Selatan;kabupaten;;\n3171010001;Blok 001;blok_sensus;kota;85\n'} note="Induk dikenali dari awalan kodenya." />
				<Field label="Berlaku mulai" name="valid_from" type="date" required value={today} hint="Nama lama tetap tersimpan sebagai riwayat." />
			</FormModal>
		{/if}
	{/snippet}
</PageHead>
<Alert ok={form?.ok} />

<form class="mb-4 flex max-w-lg gap-2" role="search">
	<input class="input" type="search" name="q" value={data.q} placeholder="Nama atau kode wilayah" aria-label="Cari wilayah" />
	<button class="btn">Cari</button>
</form>
{#if here}
	<nav class="mb-4 flex flex-wrap gap-x-2 text-sm" aria-label="Induk wilayah">
		<a class="link" href="/wilayah">Semua</a>
		{#each data.regions.path as r, i (r.code)}
			<span class="text-muted">/</span>
			{#if i === data.regions.path.length - 1}<span class="font-semibold">{r.name}</span>{:else}<a class="link" href={open(r.code)}>{r.name}</a>{/if}
		{/each}
	</nav>
{/if}
<div class="mb-5"><AreaMap areas={data.areas} onpick={(code) => goto(open(code))} /></div>

{#if data.regions.items.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Nama</th><th>Kode</th><th>Tingkat</th><th>Strata</th><th class="num">Ukuran</th><th class="num">Isi</th><th>Batas</th></tr></thead>
			<tbody>
				{#each data.regions.items as r (r.code)}
					<tr>
						<td><a class="link" href={open(r.code)}>{r.name}</a></td>
						<td class="tabular-nums">{r.code}</td>
						<td>{regionLevel[r.level] ?? r.level}</td>
						<td>{r.stratum}</td>
						<td class="num">{r.size == null ? '' : num(r.size)}</td>
						<td class="num">{r.children || ''}</td>
						<td>{r.has_area ? 'Ada' : ''}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else if !here}
	<Empty title={data.q ? 'Tidak ada wilayah yang cocok' : 'Belum ada wilayah'}>{data.q ? 'Coba kode atau potongan nama lain.' : 'Unggah master wilayah lebih dulu. Kegiatan, unit, dan tugas merujuk ke kode wilayah ini.'}</Empty>
{/if}
{#if data.history.length > 1}
	<section class="mt-6">
		<h2>Riwayat</h2>
		<ul class="mt-2 grid gap-1">
			{#each data.history as h (h.valid_from)}<li>{h.name}, {date(h.valid_from)} sampai {h.valid_to ? date(h.valid_to) : 'sekarang'}</li>{/each}
		</ul>
	</section>
{/if}

{#if !here && !data.q}
	<section class="mt-10">
		<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
			<div><h2>Klasifikasi</h2><p class="text-muted">Daftar kode baku seperti KBLI dan KBJI.</p></div>
			{#if editor}
				<FormModal label="Unggah klasifikasi" action="?/reference" submit="Unggah klasifikasi" note="Kode yang sama akan mengganti isi lamanya.">
					<div class="grid gap-5 sm:grid-cols-2">
						<Field label="Kode klasifikasi" name="code" required placeholder="kbli_2025" pattern="[a-z][a-z0-9_]*" hint="Huruf kecil, angka, garis bawah." />
						<Field label="Nama" name="title" required placeholder="KBLI 2025" />
					</div>
					<CsvField name="klasifikasi" sample={'kode;label\n01111;Pertanian jagung\n'} />
				</FormModal>
			{/if}
		</div>
		{#if data.references.length}
			<ul class="card grid gap-3">
				{#each data.references as r (r.code)}<li class="flex flex-wrap justify-between gap-2"><span class="font-semibold">{r.title}</span><span class="hint">{num(r.items)} kode, diperbarui {dateTime(r.updated_at)}</span></li>{/each}
			</ul>
		{:else}<Empty title="Belum ada klasifikasi" />{/if}
	</section>
{/if}
