<script lang="ts">
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { date, num, percent } from '#lib/format.ts';
	let { data } = $props();
	const name = (id: string) => data.crew.find((c) => c.id === id)?.name ?? 'Petugas lain';
</script>

<section class="mb-10">
	<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
		<div><h2>Wawancara ulang</h2><p class="max-w-prose text-muted">Sebagian dokumen setiap petugas dipilih acak dan diwawancara lagi oleh orang lain. Jawabannya dibandingkan otomatis.</p></div>
		<FormModal label="Pilih dokumen" title="Pilih dokumen untuk wawancara ulang" action="?/choose" submit="Pilih acak" kind="btn btn-primary" disabled={!data.crew.length || data.campaign.status !== 'berjalan'}>
			<Field label="Dokumen per petugas" name="per_worker" type="number" min={1} max={20} required value={2} />
			<SelectField label="Pewawancara ulang" name="to" required value={data.crew[0]?.id} options={data.crew} hint="Dokumennya sendiri tidak ikut terpilih." />
		</FormModal>
	</div>
	{#if data.repeats.length}
		<div class="table-wrap">
			<table class="table">
				<thead><tr><th>Dipilih</th><th>Dokumen</th><th class="num">Jawaban sama</th><th>Pertanyaan yang berbeda</th></tr></thead>
				<tbody>
					{#each data.repeats as r (r.origin_id)}
						<tr>
							<td class="whitespace-nowrap">{date(r.created_at.slice(0, 10))}</td>
							<td><a class="link" href="/dokumen/{r.origin_id}">Isian pertama</a>, <a class="link" href="/dokumen/{r.repeat_id}">isian ulang</a></td>
							<td class="num">{r.compared ? `${percent(r.matched ?? 0, r.compared)}%` : 'Belum dikirim'}</td>
							<td>{r.differences?.map((d) => d.replace(/^v_/, '').replaceAll('_', ' ')).join(', ') ?? ''}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else}<Empty title="Belum ada wawancara ulang" />{/if}
</section>
<section>
	<h2>Pola isian per petugas</h2>
	<p class="mb-3 max-w-prose text-muted">Bahan pemeriksaan, bukan bukti kesalahan. Dihitung ulang setiap setengah jam untuk petugas dengan paling sedikit lima dokumen.</p>
	{#if data.patterns.length}
		<div class="table-wrap">
			<table class="table">
				<thead><tr><th>Petugas</th><th class="num">Dokumen</th><th class="num">Keseragaman jawaban</th><th class="num">Jawaban tidak tahu</th><th>Keterangan</th></tr></thead>
				<tbody>
					{#each data.patterns as p (p.user_id)}
						<tr><td class="font-semibold">{name(p.user_id)}</td><td class="num">{num(p.documents)}</td><td class="num">{percent(p.uniformity, 1)}%</td><td class="num">{percent(p.unknown_share, 1)}%</td><td>{#if p.unusual}<span class="badge badge-notice">Jauh berbeda dari rekan</span>{/if}</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else}<Empty title="Belum cukup dokumen" />{/if}
</section>
