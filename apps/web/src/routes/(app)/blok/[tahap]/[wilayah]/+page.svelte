<script lang="ts">
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import AreaMap from '#lib/components/AreaMap.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { blockStatus, unitKind } from '#lib/labels.ts';
	import UnitFields from './UnitFields.svelte';
	let { data, form } = $props();
	const b = $derived(data.block);
	const buildings = $derived(b.units.filter((u) => u.kind === 'bangunan').map((u) => ({ id: u.id, name: `${u.code} ${u.identity.address}` })));
	const points = $derived(b.units.flatMap((u) => (u.identity.lat != null && u.identity.lon != null ? [{ lat: u.identity.lat, lon: u.identity.lon, label: `${u.code} ${u.identity.name}` }] : [])));
	const name = (id: string) => {
		const u = b.units.find((x) => x.id === id);
		return u ? `${u.code} ${u.identity.name || u.identity.address}` : 'Unit lain';
	};
	const waiting = $derived(b.can_review && b.block.status === 'diajukan');
</script>

<PageHead title={b.name} note={`Kode ${b.block.region_code}`} back={b.can_review ? { href: '/kegiatan', label: 'Kegiatan' } : { href: '/tugas', label: 'Tugas saya' }}>
	{#snippet actions()}
		<Badge of={blockStatus[b.block.status]} />
		{#if b.can_edit}
			{#if b.units.length}<ActionButton label="Ajukan" action="?/status" fields={{ status: 'diajukan' }} ask="Ajukan listing ini? Setelah diajukan, daftarnya tidak bisa diubah sampai dikembalikan." />{/if}
			<FormModal label="Tambah unit" action="?/add" submit="Tambah" kind="btn btn-primary">
				<SelectField label="Jenis" name="kind" required value="rumah_tangga" options={Object.entries(unitKind).map(([id, e]) => ({ id, name: e.label }))} />
				{#if buildings.length}<SelectField label="Berada di bangunan" name="parent_id" empty="Tidak dicatat" options={buildings} />{/if}
				<UnitFields />
			</FormModal>
		{:else if waiting}
			<FormModal label="Kembalikan" title="Kembalikan listing" action="?/status" submit="Kembalikan"><input type="hidden" name="status" value="dikembalikan" /><Field label="Yang perlu diperbaiki" name="note" required /></FormModal>
			<ActionButton label="Sahkan" action="?/status" fields={{ status: 'disahkan' }} kind="btn btn-primary" />
		{/if}
	{/snippet}
</PageHead>
<Alert ok={form?.ok} error={form?.error} />
{#if b.block.status === 'dikembalikan' && b.block.note}<p class="alert mb-4"><strong>Perlu diperbaiki:</strong> {b.block.note}</p>{/if}

{#if b.duplicates.length}
	<section class="card mb-6 border-amber">
		<h2>Mungkin tercatat dua kali</h2>
		<ul class="mt-3 grid gap-4">
			{#each b.duplicates as d (d.unit_a + d.unit_b)}
				<li class="border-t border-line pt-3">
					<p><strong>{name(d.unit_a)}</strong> dan <strong>{name(d.unit_b)}</strong></p>
					<p class="hint">{d.reason}</p>
					<div class="mt-2 flex flex-wrap gap-2">
						<ActionButton label="Memang berbeda" action="?/settle" fields={{ a: d.unit_a, b: d.unit_b }} />
						<ActionButton label={`Hapus ${name(d.unit_b)}`} action="?/settle" fields={{ a: d.unit_a, b: d.unit_b, remove: d.unit_b }} ask={`Hapus ${name(d.unit_b)} dari daftar?`} />
						<ActionButton label={`Hapus ${name(d.unit_a)}`} action="?/settle" fields={{ a: d.unit_a, b: d.unit_b, remove: d.unit_a }} ask={`Hapus ${name(d.unit_a)} dari daftar?`} />
					</div>
				</li>
			{/each}
		</ul>
	</section>
{/if}

{#if b.units.length}
	<div class="table-wrap mb-6">
		<table class="table">
			<thead><tr><th>Kode</th><th>Jenis</th><th>Nama</th><th>Alamat</th><th class="num">Ukuran</th>{#if b.can_edit}<th><span class="sr-only">Tindakan</span></th>{/if}</tr></thead>
			<tbody>
				{#each b.units as u (u.id)}
					<tr>
						<td class="whitespace-nowrap">{u.code}</td><td>{unitKind[u.kind].label}</td><td class="font-semibold">{u.identity.name}</td><td>{u.identity.address}</td><td class="num">{u.size}</td>
						{#if b.can_edit}
							<td><FormModal label="Ubah" title={`Ubah ${u.code}`} action="?/edit" submit="Simpan perubahan" kind="link">
								<input type="hidden" name="unit" value={u.id} /><input type="hidden" name="revision" value={u.revision} />
								<UnitFields unit={u} />
								<label class="choice"><input type="checkbox" name="remove" />Hapus dari daftar (salah catat atau sudah tidak ada)</label>
							</FormModal></td>
						{/if}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}<div class="mb-6"><Empty title="Belum ada unit di blok ini">{b.can_edit ? 'Telusuri blok dari sudut barat daya, lalu tambahkan setiap bangunan dan rumah tangga yang ditemui.' : ''}</Empty></div>{/if}
<AreaMap areas={data.areas} {points} />
