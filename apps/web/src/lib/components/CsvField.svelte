<script lang="ts">
	/** Unggahan CSV beserta contoh isinya, supaya susunan kolomnya tidak perlu ditebak. */
	let { label = 'Berkas CSV', sample, name, note }: { label?: string; sample: string; name: string; note?: string } = $props();
	const uid = $props.id();
	const header = $derived(sample.split('\n')[0]?.split(';').join(', '));
</script>

<div class="grid gap-1.5">
	<label class="label" for={uid}>{label}</label>
	<input id={uid} class="input py-2 file:mr-3 file:rounded-md file:border-0 file:bg-teal-soft file:px-3 file:py-1 file:text-sm file:font-semibold file:text-teal-dark" type="file" name="file" accept=".csv,text/csv,text/plain" required />
	<p class="hint">
		Kolom: {header}. {note}
		<a class="link" href={`data:text/csv;charset=utf-8,${encodeURIComponent('\ufeff' + sample)}`} download={`${name}.csv`}>Unduh contoh</a>
	</p>
</div>
