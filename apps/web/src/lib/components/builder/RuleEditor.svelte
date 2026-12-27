<script lang="ts">
	import type { ModelLengkap, Rule } from '@agora/form-ui';
	import Field from '#lib/components/Field.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import ConditionField from './ConditionField.svelte';

	let { model, edit }: { model: ModelLengkap; edit: (change: () => void) => void } = $props();
	const lang = $derived(model.bahasa);
	let open = $state<string | null>(null);
	const LEVEL = [
		{ id: 'galat', name: 'Galat: harus diperbaiki' },
		{ id: 'peringatan', name: 'Peringatan: perlu dipastikan' },
		{ id: 'info', name: 'Info' }
	];
	const TIME = [
		{ id: 'mengisi', name: 'Saat mengisi' },
		{ id: 'kirim', name: 'Saat dikirim' },
		{ id: 'server', name: 'Di server, dibandingkan dengan dokumen lain' }
	];
	const TONE = { galat: 'badge-danger', peringatan: 'badge-notice', info: 'badge-info' };
	const reachable = (roster?: string) => model.variabel.filter((v) => !v.roster || v.roster === roster);

	function add() {
		let n = model.rule.length + 1;
		const code = () => `R${String(n).padStart(2, '0')}`;
		while (model.rule.some((r) => r.kode === code())) n++;
		const kode = code();
		const first = model.variabel.find((v) => !v.rumus);
		if (!first) return;
		edit(() => model.rule.push({ kode, tingkat: 'peringatan', waktu: 'mengisi', bila: `bukan terisi(${first.kode})`, pada: first.kode, minta_alasan: false, pesan: { [lang]: 'Tulis pesan untuk pengisi' }, ...(first.roster && { roster: first.roster }) }));
		open = kode;
	}
	function scope(rule: Rule, roster: string) {
		edit(() => {
			rule.roster = roster || undefined;
			if (!reachable(rule.roster).some((v) => v.kode === rule.pada)) rule.pada = reachable(rule.roster)[0]?.kode ?? '';
		});
	}
</script>

<p class="mb-4 max-w-prose text-muted">Setiap aturan menandai keadaan yang salah atau janggal, misalnya umur lebih dari 120.</p>
<ul class="grid gap-3">
	{#each model.rule as r, i (r.kode)}
		<li class="rounded-xl border border-line bg-white">
			<button type="button" class="flex w-full items-start justify-between gap-3 p-4 text-left" aria-expanded={open === r.kode} onclick={() => (open = open === r.kode ? null : r.kode)}>
				<span><strong>{r.nama ?? r.pesan[lang]}</strong><br /><span class="hint">{r.kode}, bila {r.bila}</span></span><span class={['badge', TONE[r.tingkat]]}>{r.tingkat}</span>
			</button>
			{#if open === r.kode}
				<div class="grid gap-5 border-t border-line p-4">
					<ConditionField {model} variables={reachable(r.roster)} label="Ditandai bila" value={r.bila} onchange={(v) => v && edit(() => (r.bila = v))} />
					<Field label="Pesan untuk pengisi" value={r.pesan[lang] ?? ''} oninput={(e) => edit(() => (r.pesan[lang] = e.currentTarget.value))} />
					<div class="grid gap-5 sm:grid-cols-2">
						<SelectField label="Tingkat" value={r.tingkat} options={LEVEL} onchange={(e) => edit(() => (r.tingkat = e.currentTarget.value as Rule['tingkat']))} />
						<SelectField label="Diperiksa" value={r.waktu} options={TIME} onchange={(e) => edit(() => (r.waktu = e.currentTarget.value as Rule['waktu']))} />
						<SelectField label="Berlaku untuk" value={r.roster ?? ''} empty="Seluruh dokumen" options={model.roster.map((x) => ({ id: x.kode, name: `Setiap ${(x.label[lang] ?? x.kode).toLowerCase()}` }))} onchange={(e) => scope(r, e.currentTarget.value)} />
						<SelectField label="Pesan muncul di" value={r.pada} options={(r.roster ? reachable(r.roster) : model.variabel).filter((v) => !v.rumus).map((v) => ({ id: v.kode, name: v.label[lang] || v.kode }))} onchange={(e) => edit(() => (r.pada = e.currentTarget.value))} />
					</div>
					{#if r.tingkat === 'peringatan'}<label class="choice"><input type="checkbox" checked={r.minta_alasan} onchange={(e) => edit(() => (r.minta_alasan = e.currentTarget.checked))} />Pengisi harus menulis alasannya</label>{/if}
					<div><button type="button" class="btn btn-danger" onclick={() => confirm(`Hapus aturan ${r.kode}?`) && edit(() => model.rule.splice(i, 1))}>Hapus aturan</button></div>
				</div>
			{/if}
		</li>
	{/each}
</ul>
<button type="button" class="btn mt-4" onclick={add} disabled={!model.variabel.length}>Tambah aturan</button>
