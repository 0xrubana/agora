<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { dateTime, num } from '#lib/format.ts';
	import { format, jobStatus, level as levels } from '#lib/labels.ts';
	let { data } = $props();
	const manager = $derived(data.me.roles.includes('manajer_kegiatan'));
	const stages = $derived(data.campaign.stages.filter((s) => s.kind === 'pendataan'));
	let level = $state('umum');
	const busy = $derived(data.jobs.some((j) => j.status === 'antre' || j.status === 'diproses'));
	$effect(() => {
		if (!busy) return;
		const timer = setInterval(() => invalidateAll(), 3000);
		return () => clearInterval(timer);
	});
	const LEVELS = [
		{ id: 'umum', title: 'Umum', text: 'Hanya variabel umum. ID disamarkan dan wilayah sampai kabupaten.' },
		{ id: 'terbatas', title: 'Terbatas', text: 'Ditambah variabel terbatas dan wilayah lengkap.' },
		{ id: 'rahasia', title: 'Rahasia', text: 'Semua variabel, termasuk identitas.' }
	];
</script>

<div class="mb-4 flex flex-wrap items-end justify-between gap-3">
	<p class="max-w-prose text-muted">Berkas memuat dokumen yang sudah disetujui, beserta penimbang dan kamus data. Berkas dihapus setelah tujuh hari.</p>
	<FormModal label="Minta ekspor" action="?/request" submit="Minta ekspor" kind="btn btn-primary" disabled={!stages.length}>
		<SelectField label="Tahap" name="stage_id" value={stages[0]?.id} options={stages} />
		<SelectField label="Format" name="format" value="csv" options={Object.entries(format).map(([id, name]) => ({ id, name }))} />
		<fieldset>
			<legend class="label mb-1">Tingkat data</legend>
			{#each LEVELS as l (l.id)}
				<label class="choice py-1.5"><input type="radio" name="level" value={l.id} bind:group={level} /><span class="grid"><span class="font-medium">{l.title}</span><span class="hint">{l.text}</span></span></label>
			{/each}
		</fieldset>
		{#if level === 'umum'}
			<Field label="Variabel yang bisa mengenali orang (boleh kosong)" name="quasi" placeholder="umur, pekerjaan" hint="Gabungan yang dimiliki kurang dari tiga dokumen akan dikosongkan." />
		{:else}
			<Field label="Keperluan" hint={manager ? 'Dicatat di audit.' : 'Manajer kegiatan harus menyetujui permintaan ini.'}>
				{#snippet control(id)}<textarea {id} class="input" name="purpose" rows="3" required></textarea>{/snippet}
			</Field>
		{/if}
	</FormModal>
</div>
{#if data.jobs.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Diminta</th><th>Tahap</th><th>Isi</th><th>Status</th><th class="num">Dokumen</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
			<tbody>
				{#each data.jobs as j (j.id)}
					<tr>
						<td>{dateTime(j.requested_at)}<br /><span class="hint">{j.requested_by_name}</span></td>
						<td>{stages.find((s) => s.id === j.stage_id)?.name ?? ''}</td>
						<td>{format[j.format]} <Badge of={levels[j.level]} />{#if j.purpose}<br /><span class="hint">{j.purpose}</span>{/if}</td>
						<td><Badge of={jobStatus[j.status]} />{#if j.error}<br /><span class="hint">{j.error}</span>{/if}</td>
						<td class="num">{j.documents == null ? '' : num(j.documents)}{#if j.suppressed}<br /><span class="hint">{j.suppressed} disamarkan</span>{/if}</td>
						<td class="whitespace-nowrap">
							{#if j.ready && (j.level === 'umum' || j.requested_by === data.me.id)}<a class="link" href="ekspor/{j.id}" download>Unduh</a>
							{:else if j.status === 'menunggu_izin' && manager && j.requested_by !== data.me.id}
								<span class="flex gap-2"><ActionButton label="Tolak" action="?/decide" fields={{ id: j.id, approve: 'tidak' }} /><ActionButton label="Izinkan" action="?/decide" fields={{ id: j.id, approve: 'ya' }} kind="btn btn-on" /></span>
							{/if}
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}<Empty title="Belum ada ekspor">Setujui dokumen di halaman pemeriksaan, lalu minta ekspor di sini.</Empty>{/if}
