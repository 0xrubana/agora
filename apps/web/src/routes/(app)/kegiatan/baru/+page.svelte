<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import Field from '#lib/components/Field.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	let { data, form } = $props();
</script>

<PageHead title="Buat kegiatan" back={{ href: '/kegiatan', label: 'Kegiatan' }} />
<form method="post" class="card grid max-w-3xl gap-6" {@attach enhance(() => ({ update }) => update({ reset: false }))}>
	<Alert error={form?.error} />
	<div class="grid gap-5 sm:grid-cols-2">
		<Field label="Nama kegiatan" name="name" required maxlength={200} placeholder="Survei Pendataan Keluarga 2027" />
		<Field label="Kode" name="code" required maxlength={40} placeholder="SPK27" hint="Tampil di surat tugas dan laporan." />
		<Field label="Mulai" name="starts_on" type="date" required />
		<Field label="Selesai" name="ends_on" type="date" required />
	</div>
	<fieldset>
		<legend class="label">Jenis</legend>
		<div class="flex gap-6">
			<label class="choice"><input type="radio" name="kind" value="survei" checked />Survei</label>
			<label class="choice"><input type="radio" name="kind" value="sensus" />Sensus</label>
		</div>
	</fieldset>
	{#if data.campaigns.length}
		<SelectField label="Salin susunan dari" name="copy_from" empty="Mulai dari kosong" options={data.campaigns} hint="Menyalin tahap, target, wilayah kerja, dan batas peringatan." />
	{/if}
	<div><button class="btn btn-primary">Buat kegiatan</button></div>
</form>
