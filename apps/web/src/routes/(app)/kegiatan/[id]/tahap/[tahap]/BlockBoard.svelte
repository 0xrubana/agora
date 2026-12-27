<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import Badge from '#lib/components/Badge.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { date, num } from '#lib/format.ts';
	import { blockStatus } from '#lib/labels.ts';

	let { blocks, crew, stage }: { blocks: Schemas['BlockRow'][]; crew: { id: string; name: string }[]; stage: string } = $props();
	const done = $derived(blocks.filter((b) => b.status === 'disahkan').length);
	const waiting = $derived(blocks.filter((b) => b.status === 'diajukan').length);
	const free = $derived(blocks.filter((b) => !b.holder));
</script>

<div class="mb-4 flex flex-wrap items-end justify-between gap-3">
	<p class="text-muted">{done} dari {blocks.length} blok disahkan.{waiting ? ` ${waiting} menunggu keputusan Anda.` : ''}</p>
	<FormModal label="Bagikan blok" action="?/blocks" submit="Bagikan" kind="btn btn-primary" disabled={!blocks.length || !crew.length}>
		<SelectField label="Petugas" name="to" required value={crew[0]?.id} options={crew} />
		<Field label="Batas waktu (boleh kosong)" name="deadline" type="date" />
		<fieldset>
			<legend class="label">Blok</legend>
			<div class="max-h-72 overflow-y-auto">
				{#each [...free, ...blocks.filter((b) => b.holder)] as b (b.region_code)}
					<label class="choice"><input type="checkbox" name="region" value={b.region_code} />{b.name} ({b.region_code}){#if b.holder_name}<span class="hint">sekarang {b.holder_name}</span>{/if}</label>
				{/each}
			</div>
		</fieldset>
	</FormModal>
</div>
{#if !crew.length}<p class="alert mb-4">Belum ada petugas yang diterima dan punya akun di kegiatan ini.</p>{/if}
{#if blocks.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Blok</th><th>Status</th><th class="num">Unit</th><th>Petugas</th><th>Batas waktu</th></tr></thead>
			<tbody>
				{#each blocks as b (b.region_code)}
					<tr><td><a class="link" href="/blok/{stage}/{b.region_code}">{b.name}</a><br /><span class="hint">{b.region_code}</span></td><td><Badge of={blockStatus[b.status]} /></td><td class="num">{num(b.units)}</td><td>{b.holder_name ?? 'Belum dibagikan'}</td><td>{date(b.deadline)}</td></tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}<Empty title="Belum ada blok sensus">Unggah wilayah bertingkat blok sensus di halaman Wilayah, dan periksa wilayah kerja kegiatan ini.</Empty>{/if}
