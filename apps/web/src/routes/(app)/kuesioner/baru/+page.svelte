<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import Field from '#lib/components/Field.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	let { form } = $props();
	const template = $derived(form?.values.template ?? 'kerangka');
</script>

<PageHead title="Buat kuesioner" back={{ href: '/kuesioner', label: 'Kuesioner' }} />
<div class="max-w-2xl">
	<Alert error={form?.error} />
	<form method="post" class="card grid gap-6" {@attach enhance()}>
		<Field label="Judul" id="title" name="title" required maxlength={200} value={form?.values.title ?? ''} />
		<Field
			label="Kode"
			id="code"
			name="code"
			required
			maxlength={64}
			pattern="[A-Za-z_][A-Za-z0-9_]*"
			autocomplete="off"
			value={form?.values.code ?? ''}
			hint="Huruf, angka, dan garis bawah, misalnya survei_rumah_tangga. Tidak bisa diubah setelah dibuat."
		/>
		<fieldset>
			<legend class="label">Mulai dari</legend>
			<label class="choice"><input type="radio" name="template" value="kerangka" checked={template === 'kerangka'} /> Kerangka singkat</label>
			<label class="choice"><input type="radio" name="template" value="pendataan_keluarga" checked={template === 'pendataan_keluarga'} /> Contoh lengkap: pendataan keluarga</label>
		</fieldset>
		<div><button class="btn btn-primary">Buat kuesioner</button></div>
	</form>
</div>
