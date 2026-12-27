<script lang="ts">
	import type { FullModel, Question, FullVariable } from '@agora/form-ui';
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
		model: FullModel;
		question: Question;
		variable: FullVariable;
		variables: FullVariable[];
		/** Runs the change, then writes it out. */
		edit: (change: () => void) => void;
	} = $props();
	const lang = $derived(model.language);
	const list = $derived(model.code_lists.find((l) => l.code === variable.code_list));
	const shared = $derived(model.variables.filter((v) => v.code_list && v.code_list === variable.code_list).length);
	const LEVELS = [
		{ id: 'umum', name: 'Umum: boleh dibagikan' },
		{ id: 'terbatas', name: 'Terbatas: perlu izin' },
		{ id: 'rahasia', name: 'Rahasia: identitas orang' }
	];
	const special = $derived([{ code: 'tidak_tahu', label: 'Tidak tahu' }, { code: 'menolak', label: 'Menolak menjawab' }, { code: 'tidak_berlaku', label: 'Tidak berlaku' }, ...model.status.map((s) => ({ code: s.code, label: s.label[lang] ?? s.code }))]);
	let codeProblem = $state('');

	function rename(input: HTMLInputElement) {
		const next = input.value.trim();
		if (next === variable.code) return void (codeProblem = '');
		if (!validCode(next) || takenCodes(model).includes(next)) {
			codeProblem = validCode(next) ? 'This code is already in use.' : 'Pakai huruf, angka, dan garis bawah, tanpa spasi.';
			return;
		}
		codeProblem = '';
		edit(() => renameVariable(model, variable.code, next));
	}
	const text = (value: string) => (value.trim() ? { [lang]: value } : undefined);
</script>

<div class="grid gap-5 border-t border-line p-4">
	<Field label="Pertanyaan" hint={variable.roster ? 'Tulis {nama} dalam kurung kurawal untuk menyebut jawaban lain di baris yang sama.' : undefined}>
		{#snippet control(id)}<textarea {id} class="input" rows="2" value={question.text.interview[lang] ?? ''} oninput={(e) => edit(() => (question.text.interview[lang] = e.currentTarget.value))}></textarea>{/snippet}
	</Field>
	<div class="grid gap-5 sm:grid-cols-2">
		<Field label="Variabel" value={variable.code} hint={codeProblem || 'Menjadi nama kolom data.'} spellcheck="false" onchange={(e) => rename(e.currentTarget)} />
		{#if variable.data_type === 'rujukan'}
			<div><p class="label">Tipe data</p><p class="mt-2">Menunjuk baris lain di daftar {variable.to_roster}. Ubah di tampilan teks.</p></div>
		{:else}
			<SelectField label="Tipe data" value={variable.data_type} options={KINDS} onchange={(e) => edit(() => setKind(model, variable, e.currentTarget.value as Kind))} />
		{/if}
		{#if isNumber(variable.data_type)}<Field label="Satuan (boleh kosong)" value={variable.unit ?? ''} placeholder="tahun" oninput={(e) => edit(() => (variable.unit = e.currentTarget.value || undefined))} />{/if}
	</div>
	{#if isChoice(variable.data_type) && list}
		<fieldset class="grid gap-2">
			<legend class="label mb-1.5">Pilihan jawaban</legend>
			{#each list.options as p, i (i)}
				<div class="flex gap-2">
					<input class="input w-20" type="number" aria-label="Kode pilihan" value={p.code} onchange={(e) => edit(() => (p.code = Math.trunc(Number(e.currentTarget.value))))} />
					<input class="input" aria-label="Teks pilihan" value={p.label[lang] ?? ''} oninput={(e) => edit(() => (p.label[lang] = e.currentTarget.value))} />
					<button type="button" class="btn" aria-label={`Hapus pilihan ${p.label[lang]}`} disabled={list.options.length < 2} onclick={() => edit(() => list.options.splice(i, 1))}>Hapus</button>
				</div>
			{/each}
			<button type="button" class="link w-fit text-sm" onclick={() => edit(() => list.options.push({ code: Math.max(0, ...list.options.map((p) => p.code)) + 1, label: { [lang]: 'Pilihan baru' } }))}>Tambah pilihan</button>
			{#if shared > 1}<p class="hint">Daftar ini dipakai {shared} pertanyaan. Perubahannya berlaku untuk semuanya.</p>{/if}
		</fieldset>
	{/if}
	<label class="choice"><input type="checkbox" checked={question.required} onchange={(e) => edit(() => (question.required = e.currentTarget.checked))} />Wajib dijawab</label>
	<ConditionField {model} {variables} label="Kapan ditanyakan" optional value={question.visible_if ?? ''} onchange={(v) => edit(() => (question.visible_if = v || undefined))} />
	<details>
		<summary class="text-sm font-semibold text-teal">Pengaturan lain</summary>
		<div class="mt-4 grid gap-5">
			<Field label="Teks bila responden mengisi sendiri (boleh kosong)" value={question.text.self_completion?.[lang] ?? ''} oninput={(e) => edit(() => (question.text.self_completion = text(e.currentTarget.value)))} />
			<div class="grid gap-5 sm:grid-cols-2">
				<Field label="Nama di data" value={variable.label[lang] ?? ''} oninput={(e) => edit(() => (variable.label[lang] = e.currentTarget.value))} />
			</div>
			<SelectField label="Kerahasiaan" value={variable.confidentiality ?? ''} empty={variable.confidentiality ? undefined : 'Belum ditentukan'} options={LEVELS} onchange={(e) => edit(() => (variable.confidentiality = (e.currentTarget.value || null) as FullVariable['confidentiality']))} />
			<fieldset>
				<legend class="label">Boleh dijawab juga dengan</legend>
				{#each special as s (s.code)}
					<label class="choice"><input type="checkbox" checked={variable.special_statuses?.includes(s.code)} onchange={(e) => edit(() => (variable.special_statuses = special.map((x) => x.code).filter((k) => (k === s.code ? e.currentTarget.checked : variable.special_statuses?.includes(k)))))} />{s.label}</label>
				{/each}
			</fieldset>
			<Field label="Penjelasan untuk pengisi (boleh kosong)">
				{#snippet control(id)}<textarea {id} class="input" rows="2" value={variable.concept?.[lang] ?? ''} oninput={(e) => edit(() => (variable.concept = text(e.currentTarget.value)))}></textarea>{/snippet}
			</Field>
		</div>
	</details>
</div>
