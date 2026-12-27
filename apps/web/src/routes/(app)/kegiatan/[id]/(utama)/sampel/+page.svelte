<script lang="ts">
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { dateTime, num } from '#lib/format.ts';
	import { method as methods } from '#lib/labels.ts';
	let { data } = $props();
	const expert = $derived(data.me.roles.includes('metodolog'));
	let target = $state('unit');
	let method = $state('sistematik');
	const allowed = $derived(
		Object.entries(methods)
			.filter(([id]) => target === 'unit' || id !== 'dua_tahap')
			.map(([id, e]) => ({ id, name: e.label }))
	);
	const blockDraws = $derived(data.samples.filter((s) => s.target === 'blok'));
	const unitDraws = $derived(data.samples.filter((s) => s.target === 'unit'));
	const size = $derived(method === 'berstrata' ? 'Sampel per strata' : method === 'dua_tahap' ? 'Sampel per blok' : 'Jumlah sampel');
</script>

{#if data.replacements.length}
	<section class="card mb-6 border-amber">
		<h2>Penggantian yang menunggu keputusan</h2>
		<ul class="mt-3 grid gap-3">
			{#each data.replacements as r (r.id)}
				<li class="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-3">
					<span><strong>{r.code}</strong>, wilayah {r.region_code}<br /><span class="hint">{r.reason}</span></span>
					<span class="flex gap-2">
						<ActionButton label="Tolak" action="?/replace" fields={{ id: r.id, approve: 'tidak' }} />
						<ActionButton label="Setujui" action="?/replace" fields={{ id: r.id, approve: 'ya' }} kind="btn btn-on" />
					</span>
				</li>
			{/each}
		</ul>
	</section>
{/if}

<section class="mb-8">
	<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
		<div><h2>Kerangka sampel</h2><p class="max-w-prose text-muted">Membekukan daftar unit yang sudah disahkan, supaya penarikan bisa diulang dengan hasil yang sama.</p></div>
		<ActionButton label="Bekukan kerangka" action="?/freeze" />
	</div>
	{#if data.frames.length}
		<ul class="card grid gap-2">
			{#each data.frames as f (f.id)}<li class="flex flex-wrap justify-between gap-2"><span class="font-semibold">Versi {f.version}, {num(f.units)} unit</span><span class="hint">{dateTime(f.frozen_at)}, sidik {f.digest.slice(0, 12)}</span></li>{/each}
		</ul>
	{:else}<Empty title="Belum ada kerangka" />{/if}
</section>

<section class="mb-8">
	<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
		<h2>Penarikan sampel</h2>
		{#if expert}
			<FormModal label="Tarik sampel" action="?/draw" submit="Tarik sampel" kind="btn btn-primary">
				<Field label="Nama" name="name" required placeholder="Sampel rumah tangga" />
				<fieldset>
					<legend class="label">Yang ditarik</legend>
					<div class="flex gap-6">
						<label class="choice"><input type="radio" name="target" value="unit" bind:group={target} />Unit</label>
						<label class="choice"><input type="radio" name="target" value="blok" bind:group={target} onchange={() => method === 'dua_tahap' && (method = 'pps_sistematik')} />Blok sensus untuk dilisting</label>
					</div>
				</fieldset>
				<SelectField label="Metode" name="method" bind:value={method} options={allowed} hint={method === 'pps_sistematik' ? 'Peluang terpilih sebanding dengan ukuran.' : method === 'dua_tahap' ? 'Menarik unit di dalam blok yang sudah terpilih.' : undefined} />
				{#if target === 'unit'}
					<SelectField label="Kerangka" name="frame_id" required value={data.frames[0]?.id} options={data.frames.map((f) => ({ id: f.id, name: `Versi ${f.version}, ${f.units} unit` }))} hint={data.frames.length ? undefined : 'Bekukan kerangka dulu.'} />
				{/if}
				{#if method === 'dua_tahap'}
					<SelectField label="Penarikan blok" name="parent_id" required value={blockDraws[0]?.id} options={blockDraws} hint={blockDraws.length ? undefined : 'Tarik sampel blok dulu.'} />
				{/if}
				<div class="grid gap-5 sm:grid-cols-2">
					<Field label={size} name="n" type="number" min={1} required />
					<Field label="Cadangan" name="reserve" type="number" min={0} value={0} hint="Dipakai bila unit terpilih tidak bisa didata." />
				</div>
				{#if method === 'berstrata'}
					<Field label="Jumlah khusus per strata (boleh kosong)" hint="Satu strata per baris. Strata lain memakai jumlah di atas.">
						{#snippet control(id)}<textarea {id} class="input" name="per_stratum" rows="3" placeholder={'kota: 40\ndesa: 60'}></textarea>{/snippet}
					</Field>
				{/if}
				<Field label="Benih acak (boleh kosong)" name="seed" inputmode="numeric" hint="Isi hanya untuk mengulang penarikan sebelumnya." />
			</FormModal>
		{/if}
	</div>
	{#if data.samples.length}
		<div class="table-wrap">
			<table class="table">
				<thead><tr><th>Nama</th><th>Metode</th><th class="num">Terpilih</th><th class="num">Cadangan</th><th>Benih</th><th>Ditarik</th></tr></thead>
				<tbody>
					{#each data.samples as s (s.id)}
						<tr><td><a class="link" href="sampel/{s.id}">{s.name}</a></td><td>{methods[s.method].label}, {s.target === 'blok' ? 'blok' : 'unit'}</td><td class="num">{num(s.selected)}</td><td class="num">{num(s.reserves)}</td><td class="tabular-nums">{s.seed}</td><td>{dateTime(s.drawn_at)}</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else}<Empty title="Belum ada penarikan">Tanpa penarikan sampel, tahap pendataan mencakup semua unit.</Empty>{/if}
</section>

{#if unitDraws.length && data.stages.length}
	<section>
		<h2 class="mb-3">Pemakaian</h2>
		<ul class="card grid gap-3">
			{#each data.stages as s (s.id)}
				<li class="flex flex-wrap items-center justify-between gap-3">
					<span><strong>{s.name}</strong> memakai {data.samples.find((d) => d.id === s.draw)?.name ?? 'semua unit'}</span>
					<FormModal label="Ganti sampel" title={`Sampel untuk ${s.name}`} action="?/use" submit="Pakai sampel ini" note="Unit yang sudah dibagikan ke petugas tidak ditarik kembali.">
						<input type="hidden" name="stage" value={s.id} />
						<SelectField label="Penarikan" name="draw" value={s.draw ?? unitDraws[0]?.id} options={unitDraws} />
					</FormModal>
				</li>
			{/each}
		</ul>
	</section>
{/if}
