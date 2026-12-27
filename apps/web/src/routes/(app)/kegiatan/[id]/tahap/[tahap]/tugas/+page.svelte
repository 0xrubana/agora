<script lang="ts">
	import CsvField from '#lib/components/CsvField.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { num } from '#lib/format.ts';
	let { data } = $props();
	let mode = $state('otomatis');
	const s = $derived(data.status);
	const most = $derived(Math.max(...s.workers.map((w) => w.assigned), 1));
	const MODES = [
		{ id: 'otomatis', title: 'Otomatis', text: 'Dibagi rata menurut beban dan kedekatan wilayah.' },
		{ id: 'wilayah', title: 'Satu wilayah ke satu petugas', text: 'Semua unit yang belum dibagi di wilayah itu.' },
		{ id: 'csv', title: 'Dari berkas CSV', text: 'Bila pembagiannya sudah disusun sendiri.' }
	];
</script>

<div class="mb-4 flex flex-wrap items-end justify-between gap-3">
	<div>
		<p class="text-lg"><strong>{num(s.unassigned)}</strong> dari {num(s.total)} unit belum dibagikan</p>
		<p class="hint">Unit yang mengisi sendiri lewat undangan sudah dihitung.</p>
	</div>
	<FormModal label="Bagikan tugas" action="?/assign" submit="Bagikan" kind="btn btn-primary" disabled={!s.unassigned || !data.crew.length}>
		<fieldset>
			<legend class="label mb-1">Cara membagi</legend>
			{#each MODES as m (m.id)}<label class="choice py-1.5"><input type="radio" name="mode" value={m.id} bind:group={mode} /><span class="grid"><span class="font-medium">{m.title}</span><span class="hint">{m.text}</span></span></label>{/each}
		</fieldset>
		{#if mode === 'wilayah'}
			<div class="grid gap-5 sm:grid-cols-2">
				<Field label="Kode wilayah" name="region" required inputmode="numeric" />
				<SelectField label="Petugas" name="to" required value={data.crew[0]?.id} options={data.crew} />
			</div>
		{:else if mode === 'csv'}
			<CsvField name="pembagian" sample={'unit;petugas\nRT-001;P001\n'} note="Isi kode unit dan kode petugas." />
		{/if}
		<Field label="Batas waktu (boleh kosong)" name="deadline" type="date" min={data.stage.starts_on} max={data.stage.ends_on} />
	</FormModal>
</div>
{#if !data.crew.length}
	<p class="alert mb-4">Belum ada petugas yang diterima dan punya akun. Atur di <a class="link" href="/kegiatan/{data.campaign.id}/petugas">Petugas dan tim</a>.</p>
{/if}
{#if s.workers.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Petugas</th><th>Tim</th><th class="w-2/5">Beban</th><th class="num">Tugas</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
			<tbody>
				{#each s.workers as w (w.user_id)}
					<tr>
						<td><span class="font-semibold">{w.name}</span><br /><span class="hint">{w.code}</span></td>
						<td>{w.team ?? ''}</td>
						<td class="align-middle!"><div class="h-2.5 rounded bg-chart-done" style:width={`${(w.assigned / most) * 100}%`}></div></td>
						<td class="num">{num(w.assigned)}</td>
						<td>
							{#if w.assigned && data.crew.length > 1}
								<FormModal label="Alihkan" title={`Alihkan tugas ${w.name}`} action="?/transfer" submit="Alihkan tugas" kind="link" note="Semua tugas yang belum selesai pindah beserta isian yang sudah tersimpan.">
									<input type="hidden" name="from" value={w.user_id} />
									<SelectField label="Dialihkan ke" name="to" required options={data.crew.filter((c) => c.id !== w.user_id)} value={data.crew.find((c) => c.id !== w.user_id)?.id} />
									<Field label="Alasan" name="reason" required placeholder="Sakit sampai akhir pekan" />
								</FormModal>
							{/if}
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}<Empty title="Belum ada petugas di kegiatan ini" />{/if}
