<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import { stageKind } from '#lib/labels.ts';
	import Field from './Field.svelte';
	import SelectField from './SelectField.svelte';

	let { stage, forms, campaign }: { stage?: Schemas['Stage']; forms: Schemas['FormSummary'][]; campaign: Schemas['Campaign'] } = $props();
	// svelte-ignore state_referenced_locally -- initial value only
	let kind = $state<string>(stage?.kind ?? 'pendataan');
	const chosen = $derived(stage?.form_id ? `${stage.form_id}/${stage.form_version}` : '');
	const options = $derived.by(() => {
		const all = forms.map((f) => ({ id: `${f.id}/${f.published}`, name: `${f.title}, versi ${f.published}` }));
		if (chosen && !all.some((o) => o.id === chosen)) all.unshift({ id: chosen, name: `Versi yang dipakai sekarang (${stage?.form_version})` });
		return all;
	});
</script>

{#if stage}<input type="hidden" name="id" value={stage.id} />{/if}
<div class="grid gap-5 sm:grid-cols-2">
	<SelectField label="Jenis tahap" name="kind" bind:value={kind} options={Object.entries(stageKind).map(([id, e]) => ({ id, name: e.label }))} />
	<Field label="Nama tahap" name="name" required maxlength={120} value={stage?.name} placeholder="Pendataan rumah tangga" />
	<Field label="Mulai" name="starts_on" type="date" required value={stage?.starts_on ?? campaign.starts_on} />
	<Field label="Selesai" name="ends_on" type="date" required value={stage?.ends_on ?? campaign.ends_on} />
</div>
{#if kind === 'pendataan'}
	<SelectField label="Kuesioner" name="form" value={chosen} {options} empty="Belum dipilih" hint="Hanya kuesioner yang sudah terbit. Wajib dipilih sebelum kegiatan dimulai." />
{/if}
<Field label="Tahap dianggap selesai pada" name="completion_pct" type="number" min={1} max={100} required value={stage?.completion_pct ?? 100} hint="Persen dari target." />
