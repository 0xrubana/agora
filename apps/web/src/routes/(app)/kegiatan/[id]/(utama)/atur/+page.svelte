<script lang="ts">
	import { enhance } from '$app/forms';
	import Field from '#lib/components/Field.svelte';
	let { data } = $props();
	const c = $derived(data.campaign);
	const LIMITS = [
		{ key: 'behind_pct', label: 'Tertinggal dari jadwal', unit: 'poin persen' },
		{ key: 'silent_hours', label: 'Petugas tidak mengirim apa pun', unit: 'jam' },
		{ key: 'queue_days', label: 'Dokumen menunggu diperiksa', unit: 'hari' },
		{ key: 'returned_pct', label: 'Dokumen dikembalikan', unit: 'persen dari yang diperiksa' },
		{ key: 'nonresponse_ratio', label: 'Tanpa respons', unit: 'kali rata-rata kabupaten' },
		{ key: 'distance_m', label: 'Jarak lokasi isian ke titik unit', unit: 'meter' },
		{ key: 'fast_percentile', label: 'Pengisian terlalu cepat', unit: 'persen tercepat' }
	] as const;
</script>

<form method="post" class="grid max-w-3xl gap-5" {@attach enhance(() => ({ update }) => update({ reset: false }))}>
	<section class="card grid gap-5">
		<h2>Kegiatan</h2>
		<Field label="Nama kegiatan" name="name" required value={c.name} />
		<div class="grid gap-5 sm:grid-cols-2">
			<Field label="Mulai" name="starts_on" type="date" required value={c.starts_on} />
			<Field label="Selesai" name="ends_on" type="date" required value={c.ends_on} />
		</div>
		<Field label="Wilayah kerja" name="regions" value={c.regions.join(', ')} placeholder="3171, 3172" hint="Kode wilayah, dipisah koma. Kosongkan untuk semua wilayah." />
		<Field label="Catatan">{#snippet control(id)}<textarea {id} class="input" name="notes" rows="3" value={c.notes}></textarea>{/snippet}</Field>
	</section>
	<section class="card grid gap-4">
		<div><h2>Batas peringatan</h2><p class="text-muted">Dasbor memberi peringatan bila angka ini terlewati.</p></div>
		{#each LIMITS as l (l.key)}
			<label class="grid items-center gap-x-4 gap-y-1 sm:grid-cols-[1fr_7rem_13rem]"><span>{l.label}</span><input class="input" type="number" name={l.key} min="0" step="any" required value={c.thresholds[l.key]} /><span class="hint">{l.unit}</span></label>
		{/each}
	</section>
	<div><button class="btn btn-primary">Simpan pengaturan</button></div>
</form>
