<script lang="ts">
	import type { ModelLengkap, Pertanyaan, VariabelLengkap } from '@agora/form-ui';
	import { validCode } from '@agora/form-ui';
	import Field from '#lib/components/Field.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { isChoice, isNumber, KINDS, renameVariable, setKind, takenCodes, type Kind } from '#lib/builder.ts';
	import ConditionField from './ConditionField.svelte';

	let {
		model,
		question,
		variable,
		variables,
		edit
	}: {
		model: ModelLengkap;
		question: Pertanyaan;
		variable: VariabelLengkap;
		variables: VariabelLengkap[];
		/** Menjalankan perubahan lalu menuliskannya. */
		edit: (change: () => void) => void;
	} = $props();
	const lang = $derived(model.bahasa);
	const list = $derived(model.daftar_kode.find((l) => l.kode === variable.daftar_kode));
	const shared = $derived(model.variabel.filter((v) => v.daftar_kode && v.daftar_kode === variable.daftar_kode).length);
	const LEVELS = [
		{ id: 'umum', name: 'Umum: boleh dibagikan' },
		{ id: 'terbatas', name: 'Terbatas: perlu izin' },
		{ id: 'rahasia', name: 'Rahasia: identitas orang' }
	];
	const special = $derived([{ kode: 'tidak_tahu', label: 'Tidak tahu' }, { kode: 'menolak', label: 'Menolak menjawab' }, { kode: 'tidak_berlaku', label: 'Tidak berlaku' }, ...model.status.map((s) => ({ kode: s.kode, label: s.label[lang] ?? s.kode }))]);
	let codeProblem = $state('');

	function rename(input: HTMLInputElement) {
		const next = input.value.trim();
		if (next === variable.kode) return void (codeProblem = '');
		if (!validCode(next) || takenCodes(model).includes(next)) {
			codeProblem = validCode(next) ? 'Kode ini sudah dipakai.' : 'Pakai huruf, angka, dan garis bawah, tanpa spasi.';
			return;
		}
		codeProblem = '';
		edit(() => renameVariable(model, variable.kode, next));
	}
	const text = (value: string) => (value.trim() ? { [lang]: value } : undefined);
</script>

<div class="grid gap-5 border-t border-line p-4">
	<Field label="Pertanyaan" hint={variable.roster ? 'Tulis {nama} dalam kurung kurawal untuk menyebut jawaban lain di baris yang sama.' : undefined}>
		{#snippet control(id)}<textarea {id} class="input" rows="2" value={question.teks.wawancara[lang] ?? ''} oninput={(e) => edit(() => (question.teks.wawancara[lang] = e.currentTarget.value))}></textarea>{/snippet}
	</Field>
	<div class="grid gap-5 sm:grid-cols-2">
		{#if variable.tipe === 'rujukan'}
			<div><p class="label">Jenis jawaban</p><p class="mt-2">Menunjuk baris lain di daftar {variable.ke}. Ubah di tampilan teks.</p></div>
		{:else}
			<SelectField label="Jenis jawaban" value={variable.tipe} options={KINDS} onchange={(e) => edit(() => setKind(model, variable, e.currentTarget.value as Kind))} />
		{/if}
		{#if isNumber(variable.tipe)}<Field label="Satuan (boleh kosong)" value={variable.satuan ?? ''} placeholder="tahun" oninput={(e) => edit(() => (variable.satuan = e.currentTarget.value || undefined))} />{/if}
	</div>
	{#if isChoice(variable.tipe) && list}
		<fieldset class="grid gap-2">
			<legend class="label mb-1.5">Pilihan jawaban</legend>
			{#each list.pilihan as p, i (i)}
				<div class="flex gap-2">
					<input class="input w-20" type="number" aria-label="Kode pilihan" value={p.kode} onchange={(e) => edit(() => (p.kode = Math.trunc(Number(e.currentTarget.value))))} />
					<input class="input" aria-label="Teks pilihan" value={p.label[lang] ?? ''} oninput={(e) => edit(() => (p.label[lang] = e.currentTarget.value))} />
					<button type="button" class="btn" aria-label={`Hapus pilihan ${p.label[lang]}`} disabled={list.pilihan.length < 2} onclick={() => edit(() => list.pilihan.splice(i, 1))}>Hapus</button>
				</div>
			{/each}
			<button type="button" class="link w-fit text-sm" onclick={() => edit(() => list.pilihan.push({ kode: Math.max(0, ...list.pilihan.map((p) => p.kode)) + 1, label: { [lang]: 'Pilihan baru' } }))}>Tambah pilihan</button>
			{#if shared > 1}<p class="hint">Daftar ini dipakai {shared} pertanyaan. Perubahannya berlaku untuk semuanya.</p>{/if}
		</fieldset>
	{/if}
	<label class="choice"><input type="checkbox" checked={question.wajib} onchange={(e) => edit(() => (question.wajib = e.currentTarget.checked))} />Wajib dijawab</label>
	<ConditionField {model} {variables} label="Kapan ditanyakan" optional value={question.tampil_bila ?? ''} onchange={(v) => edit(() => (question.tampil_bila = v || undefined))} />
	<details>
		<summary class="text-sm font-semibold text-teal">Pengaturan lain</summary>
		<div class="mt-4 grid gap-5">
			<Field label="Teks bila responden mengisi sendiri (boleh kosong)" value={question.teks.mandiri?.[lang] ?? ''} oninput={(e) => edit(() => (question.teks.mandiri = text(e.currentTarget.value)))} />
			<div class="grid gap-5 sm:grid-cols-2">
				<Field label="Nama di data" value={variable.label[lang] ?? ''} oninput={(e) => edit(() => (variable.label[lang] = e.currentTarget.value))} />
				<Field label="Kode variabel" value={variable.kode} hint={codeProblem || 'Menjadi nama kolom saat diekspor.'} spellcheck="false" onchange={(e) => rename(e.currentTarget)} />
			</div>
			<SelectField label="Kerahasiaan" value={variable.kerahasiaan ?? ''} empty={variable.kerahasiaan ? undefined : 'Belum ditentukan'} options={LEVELS} onchange={(e) => edit(() => (variable.kerahasiaan = (e.currentTarget.value || null) as VariabelLengkap['kerahasiaan']))} />
			<fieldset>
				<legend class="label">Boleh dijawab juga dengan</legend>
				{#each special as s (s.kode)}
					<label class="choice"><input type="checkbox" checked={variable.status_khusus?.includes(s.kode)} onchange={(e) => edit(() => (variable.status_khusus = special.map((x) => x.kode).filter((k) => (k === s.kode ? e.currentTarget.checked : variable.status_khusus?.includes(k)))))} />{s.label}</label>
				{/each}
			</fieldset>
			<Field label="Penjelasan untuk pengisi (boleh kosong)">
				{#snippet control(id)}<textarea {id} class="input" rows="2" value={variable.konsep?.[lang] ?? ''} oninput={(e) => edit(() => (variable.konsep = text(e.currentTarget.value)))}></textarea>{/snippet}
			</Field>
		</div>
	</details>
</div>
