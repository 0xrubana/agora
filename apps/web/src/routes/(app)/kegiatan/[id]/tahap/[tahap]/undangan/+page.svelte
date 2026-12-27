<script lang="ts">
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import CopyLink from '#lib/components/CopyLink.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { date, dateTime, num } from '#lib/format.ts';
	import { docStatus, verification } from '#lib/labels.ts';
	let { data } = $props();
	const until = $derived(data.stage.ends_on);
	const link = (token: string) => `${data.base}/u/${token}`;
	const running = $derived(data.campaign.status === 'berjalan');
	const template = 'Yth. {nama},\n\nAnda terpilih untuk mengisi kuesioner kami. Silakan mengisi lewat tautan berikut:\n{tautan}\n\nAtau masukkan kode {kode} di halaman pengisian. Mohon diisi sebelum {batas}.\n\nTerima kasih.';
</script>

{#if !data.mailReady}
	<p class="alert mb-6" role="status">Server email belum diatur. Undangan dan kode verifikasi lewat email belum akan sampai ke responden. Untuk sementara, bagikan tautan atau kodenya langsung.</p>
{/if}
{#if data.candidates.length}
	<section class="card mb-8 border-amber">
		<h2>Isian yang belum cocok dengan daftar unit</h2>
		<p class="text-muted">Datang dari tautan umum. Cocokkan dengan unit yang ada, atau simpan terpisah agar tidak ikut estimasi.</p>
		<ul class="mt-3 grid gap-3">
			{#each data.candidates as c (c.response_id)}
				<li class="flex flex-wrap items-end justify-between gap-3 border-t border-line pt-3">
					<span><strong>{c.identity.name}</strong><br /><span class="hint">{c.identity.address} {c.region_code}</span>{#if c.suggested_unit}<br /><span class="hint">Mirip dengan {c.suggested_unit.code}: {c.suggested_unit.identity.name}</span>{/if}</span>
					<span class="flex flex-wrap gap-2">
						<ActionButton label="Simpan terpisah" action="?/match" fields={{ id: c.response_id }} />
						<FormModal label="Cocokkan" title={`Cocokkan isian ${c.identity.name}`} action="?/match" submit="Cocokkan" kind="btn btn-on">
							<input type="hidden" name="id" value={c.response_id} />
							<Field label="Kode unit" name="unit_code" required value={c.suggested_unit?.code} />
						</FormModal>
					</span>
				</li>
			{/each}
		</ul>
	</section>
{/if}

<section class="mb-10">
	<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
		<div><h2>Undangan</h2><p class="max-w-prose text-muted">Satu tautan dan kode untuk setiap unit.</p></div>
		<div class="flex flex-wrap gap-2">
			{#if data.unique.length}
				<a class="btn" href="undangan/berkas" download>Unduh untuk dicetak</a>
				<FormModal label="Kirim email" title="Kirim undangan lewat email" action="?/email" submit="Kirim email" note="Dikirim ke yang belum selesai mengisi. Pengiriman ulang menjadi pengingat.">
					<Field label="Judul" name="subject" required value={`Undangan mengisi ${data.campaign.name}`} />
					<Field label="Isi" hint="Bagian dalam kurung kurawal diganti otomatis untuk setiap penerima.">{#snippet control(id)}<textarea {id} class="input" name="body" rows="9" required value={template}></textarea>{/snippet}</Field>
				</FormModal>
			{/if}
			<FormModal label="Buat undangan" action="?/invite" submit="Buat undangan" kind="btn btn-primary" note="Dibuat untuk unit yang belum punya undangan dan belum dibagikan ke petugas." disabled={!running}>
				<Field label="Berlaku sampai" name="until" type="date" required value={until} />
			</FormModal>
		</div>
	</div>
	{#if data.unique.length}
		<div class="table-wrap">
			<table class="table">
				<thead><tr><th>Unit</th><th>Isian</th><th>Dibuka</th><th>Berlaku sampai</th><th>Tautan</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
				<tbody>
					{#each data.unique as l (l.id)}
						<tr>
							<td class="font-semibold">{l.label}</td>
							<td>{#if l.revoked_at}<span class="badge badge-danger">Dicabut</span>{:else if l.status}<Badge of={docStatus[l.status]} />{/if}</td>
							<td>{l.opened_at ? dateTime(l.opened_at) : 'Belum'}</td>
							<td>{date(l.expires_at.slice(0, 10))}</td>
							<td>{#if !l.revoked_at}<CopyLink url={link(l.token)} />{/if}</td>
							<td class="whitespace-nowrap">
								{#if l.revoked_at}
									<FormModal label="Buat tautan baru" action="?/reissue" submit="Buat tautan baru" kind="link"><input type="hidden" name="id" value={l.id} /><Field label="Berlaku sampai" name="until" type="date" required value={until} /></FormModal>
								{:else}<ActionButton label="Cabut" action="?/revoke" fields={{ id: l.id }} kind="link text-danger" ask={`Cabut undangan ${l.label}? Responden langsung tidak bisa membukanya.`} />{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		<div class="mt-3 flex gap-4">
			{#if data.page > 1}<a class="link" href={`?hal=${data.page - 1}`}>Sebelumnya</a>{/if}
			{#if data.unique.length >= 100}<a class="link" href={`?hal=${data.page + 1}`}>Berikutnya</a>{/if}
		</div>
	{:else}<Empty title="Belum ada undangan">{running ? 'Buat undangan untuk unit yang akan mengisi sendiri lewat web.' : 'Undangan bisa dibuat setelah kegiatan dimulai.'}</Empty>{/if}
</section>

<section>
	<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
		<div><h2>Tautan umum</h2><p class="max-w-prose text-muted">Satu tautan untuk banyak orang, misalnya di spanduk atau grup warga. Responden mengisi data dirinya dulu.</p></div>
		<FormModal label="Buat tautan umum" action="?/generic" submit="Buat tautan" disabled={!running}>
			<Field label="Nama tautan" name="label" required placeholder="Spanduk kelurahan" />
			<div class="grid gap-5 sm:grid-cols-2">
				<Field label="Batas isian (boleh kosong)" name="quota" type="number" min={1} />
				<Field label="Berlaku sampai" name="until" type="date" required value={until} />
			</div>
			<Field label="Kode wilayah (boleh kosong)" name="region_code" inputmode="numeric" hint="Isi bila tautan ini khusus satu wilayah." />
			<SelectField label="Verifikasi" name="verification" value="tanpa" options={Object.entries(verification).map(([id, e]) => ({ id, name: e.label }))} />
		</FormModal>
	</div>
	{#if data.generic.length}
		<ul class="grid gap-3">
			{#each data.generic as l (l.id)}
				<li class="card flex flex-wrap items-center justify-between gap-3">
					<span><strong>{l.label}</strong>{#if l.revoked_at}<span class="badge badge-danger ml-2">Dicabut</span>{/if}<br /><span class="hint">{num(l.used)} orang mulai{l.quota ? ` dari batas ${num(l.quota)}` : ''}, {num(l.submitted)} terkirim, berlaku sampai {date(l.expires_at.slice(0, 10))}</span></span>
					{#if !l.revoked_at}<span class="flex items-center gap-4"><CopyLink url={link(l.token)} /><ActionButton label="Cabut" action="?/revoke" fields={{ id: l.id }} kind="link text-danger" ask={`Cabut tautan ${l.label}?`} /></span>{/if}
				</li>
			{/each}
		</ul>
	{:else}<Empty title="Belum ada tautan umum" />{/if}
</section>
