<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import CsvField from '#lib/components/CsvField.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { date, num } from '#lib/format.ts';
	import { engagement, staffRole } from '#lib/labels.ts';
	let { data } = $props();
	const manager = $derived(data.me.roles.includes('manajer_kegiatan'));
	const free = $derived(data.workers.filter((w) => w.active && !data.staff.some((s) => s.worker_id === w.id)));
	const supervisors = $derived(data.staff.filter((s) => s.role === 'pengawas' && s.status === 'diterima').map((s) => ({ id: s.worker_id, name: s.name })));
	const members = $derived(data.staff.filter((s) => s.role === 'petugas' && s.status === 'diterima'));
	const options = (of: Record<string, { label: string }>) => Object.entries(of).map(([id, e]) => ({ id, name: e.label }));
</script>

{#snippet engagementFields(s?: Schemas['Staff'])}
	<div class="grid gap-5 sm:grid-cols-2">
		<SelectField label="Bertugas sebagai" name="role" value={s?.role ?? 'petugas'} options={options(staffRole)} />
		<SelectField label="Status" name="status" value={s?.status ?? 'diterima'} options={options(engagement)} />
		{#if s}
			<Field label="Nomor kontrak" name="contract_no" value={s.contract_no} />
			<Field label="Nomor surat tugas" name="letter_no" value={s.letter_no} />
			<Field label="Surat tugas berlaku sampai" name="letter_until" type="date" value={s.letter_until ?? ''} />
		{/if}
	</div>
{/snippet}
{#snippet teamFields(t?: Schemas['Team'])}
	{#if t}<input type="hidden" name="id" value={t.id} />{/if}
	<div class="grid gap-5 sm:grid-cols-2">
		<Field label="Nama tim" name="name" required value={t?.name} />
		<Field label="Anggota paling banyak" name="max_members" type="number" min={1} max={100} required value={t?.max_members ?? 8} />
	</div>
	<SelectField label="Pengawas" name="supervisor_id" required value={t?.supervisor_id ?? supervisors[0]?.id} options={supervisors} />
	<fieldset>
		<legend class="label">Anggota</legend>
		<div class="max-h-60 overflow-y-auto">
			{#each members as m (m.worker_id)}
				<label class="choice"><input type="checkbox" name="members" value={m.worker_id} checked={!!t && m.team_id === t.id} />{m.name}{#if m.team && m.team_id !== t?.id}<span class="hint">sekarang di {m.team}</span>{/if}</label>
			{:else}<p class="hint">Belum ada petugas yang diterima.</p>{/each}
		</div>
	</fieldset>
{/snippet}

<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
	<h2>Petugas kegiatan</h2>
	{#if manager}
		<div class="flex flex-wrap gap-2">
			<FormModal label="Unggah nilai pelatihan" action="?/training" submit="Unggah" disabled={!data.staff.length}>
				<CsvField name="pelatihan" sample={'kode;pelatihan;nilai;lulus\nP001;Pelatihan dasar;87,5;ya\n'} note="Kode adalah kode petugas." />
			</FormModal>
			<FormModal label="Tambah petugas kegiatan" action="?/staff" submit="Tambahkan" kind="btn btn-primary">
				{#if free.length}
					<fieldset>
						<legend class="label">Pilih petugas</legend>
						<div class="max-h-60 overflow-y-auto">
							{#each free as w (w.id)}<label class="choice"><input type="checkbox" name="worker" value={w.id} />{w.name}<span class="hint">{w.code}</span></label>{/each}
						</div>
					</fieldset>
					{@render engagementFields()}
				{:else}<p>Semua petugas aktif sudah masuk kegiatan ini. Tambahkan orang baru di halaman <a class="link" href="/petugas">Petugas</a>.</p>{/if}
			</FormModal>
		</div>
	{/if}
</div>
{#if data.staff.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Nama</th><th>Tugas</th><th>Status</th><th>Tim</th><th>Pelatihan</th><th>Surat tugas</th>{#if manager}<th><span class="sr-only">Tindakan</span></th>{/if}</tr></thead>
			<tbody>
				{#each data.staff as s (s.worker_id)}
					<tr>
						<td><span class="font-semibold">{s.name}</span><br /><span class="hint">{s.code}</span>{#if !s.user_id}<span class="badge badge-notice ml-2">Belum punya akun</span>{/if}</td>
						<td>{staffRole[s.role].label}</td>
						<td><Badge of={engagement[s.status]} /></td>
						<td>{s.team ?? ''}</td>
						<td>{#each s.trainings as t (t.title)}<div>{t.title}: {num(t.score)}{t.passed ? '' : ' (tidak lulus)'}</div>{/each}</td>
						<td>{#if s.letter_no}{s.letter_no}<br /><span class="hint">sampai {date(s.letter_until)}</span>{/if}</td>
						{#if manager}
							<td class="whitespace-nowrap">
								<FormModal label="Ubah" title={`Ubah ${s.name}`} action="?/staff" submit="Simpan" kind="link"><input type="hidden" name="worker" value={s.worker_id} />{@render engagementFields(s)}</FormModal>
								{#if s.letter_no && s.status === 'diterima'}<a class="link ml-3" href="petugas/{s.worker_id}">Surat tugas</a>{/if}
							</td>
						{/if}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}<Empty title="Belum ada petugas di kegiatan ini">Tambahkan dari daftar petugas organisasi. Hanya petugas berstatus diterima yang bisa mendapat tugas.</Empty>{/if}

<div class="mt-8 mb-4 flex flex-wrap items-center justify-between gap-3">
	<h2>Tim</h2>
	{#if manager}<FormModal label="Buat tim" action="?/team" submit="Buat tim" disabled={!supervisors.length}>{@render teamFields()}</FormModal>{/if}
</div>
{#if data.teams.length}
	<ul class="grid gap-3 sm:grid-cols-2">
		{#each data.teams as t (t.id)}
			<li class="card flex items-start justify-between gap-3">
				<div><h3 class="font-bold">{t.name}</h3><p class="hint">Pengawas {t.supervisor}, {t.members} dari {t.max_members} anggota</p></div>
				{#if manager}
					<div class="flex gap-3">
						<FormModal label="Ubah" title={`Ubah ${t.name}`} action="?/team" submit="Simpan tim" kind="link">{@render teamFields(t)}</FormModal>
						<ActionButton label="Bubarkan" action="?/remove" fields={{ id: t.id }} kind="link text-danger" ask={`Bubarkan ${t.name}? Tugas anggotanya tetap.`} />
					</div>
				{/if}
			</li>
		{/each}
	</ul>
{:else}<Empty title="Belum ada tim">{supervisors.length ? 'Tim membantu pengawas memantau petugasnya.' : 'Terima paling sedikit satu pengawas untuk membuat tim.'}</Empty>{/if}
