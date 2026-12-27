<script lang="ts" module>
	import type { LimitTexts, TypeChoice } from '#lib/builder.ts';

	/** A new variable that is not part of the questionnaire yet. */
	export type Draft = LimitTexts & { key: number; code: string; type: TypeChoice; options: string; scale: string; required: boolean; text: string };
	let keys = 0;
</script>

<script lang="ts">
	import { tick } from 'svelte';
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import { validCode, type FullBlock, type FullModel, type FullVariable } from '@agora/form-ui';
	import { addQuestion, applyLimits, dependents, hasWidth, isChoice, isNumber, limitTexts, newCode, readLimits, removeQuestion, renameVariable, SCALES, setKind, setScale, takenCodes, typeOf, TYPES } from '#lib/builder.ts';
	import QuestionEditor from './QuestionEditor.svelte';

	/** The variables of one block as a table, edited in place like the columns of a database table. */
	let {
		model,
		block,
		edit,
		drafts = $bindable()
	}: { model: FullModel; block: FullBlock; edit: (change: () => void) => void; drafts: Draft[] | undefined } = $props();

	const blank = (): Draft => ({ key: ++keys, code: '', type: 'teks', width: '', min: '', max: '', options: '', scale: SCALES[0]!.code, required: true, text: '' });
	// svelte-ignore state_referenced_locally -- only the first time a block is opened
	drafts ??= Array.from({ length: block.questions.length ? 1 : 3 }, blank);

	const lang = $derived(model.language);
	const labelled = $derived(model.roster.find((r) => r.code === block.roster)?.row_label);
	const rows = $derived(
		block.questions.flatMap((question, index) => {
			const variable = model.variables.find((v) => v.code === question.variable);
			return variable ? [{ question, variable, index }] : [];
		})
	);
	let open = $state<string | null>(null);
	let more = $state(1);
	let body: HTMLElement | undefined = $state();
	/** Problems per variable ID; the change itself has not been applied. */
	let problems = $state<Record<string, string>>({});
	/** Limits as typed, while they cannot be applied yet. */
	let pending = $state<Record<string, LimitTexts>>({});

	function codeProblem(code: string, taken: string[]) {
		if (!validCode(code)) return `"${code}" tidak bisa dipakai sebagai nama variabel. Pakai huruf, angka, dan garis bawah, tanpa spasi.`;
		return taken.includes(code) ? `Nama ${code} sudah dipakai.` : '';
	}
	const tidy = (code: string) => code.trim().replace(/\s+/g, '_');

	// ---- existing variables

	function rename(v: FullVariable, input: HTMLInputElement) {
		const next = (input.value = tidy(input.value));
		problems[v.id] = next === v.code ? '' : codeProblem(next, takenCodes(model));
		if (next !== v.code && !problems[v.id]) edit(() => renameVariable(model, v.code, next));
	}
	function limit(v: FullVariable, field: keyof LimitTexts, value: string) {
		const texts = { ...(pending[v.id] ?? limitTexts(v)), [field]: value };
		const result = readLimits(v.data_type, texts);
		problems[v.id] = result.problem;
		if (result.problem) return void (pending[v.id] = texts);
		delete pending[v.id];
		edit(() => applyLimits(v, result.limits));
	}
	function retype(v: FullVariable, type: TypeChoice) {
		delete pending[v.id];
		problems[v.id] = '';
		edit(() => setKind(model, v, type));
		if (isChoice(v.data_type) && type !== 'likert') open = v.id;
	}
	function move(index: number, by: number) {
		edit(() => {
			const [item] = block.questions.splice(index, 1);
			if (item) block.questions.splice(index + by, 0, item);
		});
	}
	function remove(index: number, code: string) {
		const { rules, questions } = dependents(model, code);
		const warning = [
			`Hapus variabel ${code}?`,
			rules.length && `Rule ${rules.map((r) => r.code).join(', ')} memakainya dan ikut dihapus.`,
			questions.length && `${questions.length} pertanyaan lain yang bergantung padanya akan selalu ditanyakan.`
		];
		if (confirm(warning.filter(Boolean).join('\n\n'))) edit(() => removeQuestion(model, block, index));
	}

	// ---- new variables

	const filled = $derived((drafts ?? []).filter((d) => d.code.trim() || d.text.trim()));
	let draftProblems = $state<Record<number, string>>({});

	async function save() {
		const taken = takenCodes(model);
		draftProblems = {};
		const ready = filled.map((d) => {
			const code = tidy(d.code) || newCode(d.text, taken);
			const { problem, limits } = readLimits(d.type, d);
			const wrong = codeProblem(code, taken) || problem;
			if (wrong) draftProblems[d.key] = wrong;
			taken.push(code);
			const words = code.replaceAll('_', ' ');
			return { ...d, code, limits, text: d.text.trim() || words.charAt(0).toUpperCase() + words.slice(1) };
		});
		if (!ready.length || Object.keys(draftProblems).length) return;
		edit(() => {
			for (const d of ready) addQuestion(model, block, d);
		});
		drafts = [blank()];
		await tick();
		body?.querySelector<HTMLInputElement>('[data-new]')?.focus();
	}
	const enter = (e: KeyboardEvent) => {
		if (e.key !== 'Enter' || !(e.target instanceof HTMLInputElement) || e.target.type === 'checkbox') return;
		e.preventDefault();
		// Leaving the field first makes it report what was typed.
		e.target.blur();
		save();
	};
	const small = 'input min-h-9 px-2 text-sm';
</script>

{#snippet limits(type: TypeChoice, texts: LimitTexts, name: string, set: (field: keyof LimitTexts, value: string) => void)}
	{const cells = $derived([
		{ field: 'width' as const, label: 'Lebar', on: hasWidth(type) },
		{ field: 'min' as const, label: 'Minimum', on: isNumber(type) },
		{ field: 'max' as const, label: 'Maksimum', on: isNumber(type) }
	])}
	{#each cells as c (c.field)}
		<td class="cell">
			{#if c.on}<input class={[small, 'num']} inputmode={type === 'desimal' || c.field !== 'width' ? 'decimal' : 'numeric'} autocomplete="off" aria-label={`${c.label} ${name}`} value={texts[c.field]} onchange={(e) => set(c.field, e.currentTarget.value)} />
			{:else}<span class="block py-2 text-center text-muted" aria-hidden="true">–</span>{/if}
		</td>
	{/each}
{/snippet}
{#snippet scales(value: string, name: string, set: (code: string) => void)}
	<select class={small} aria-label={`Skala ${name}`} {value} onchange={(e) => set(e.currentTarget.value)}>
		{#each SCALES as s (s.code)}<option value={s.code}>{s.name}</option>{/each}
	</select>
{/snippet}
{#snippet types(value: TypeChoice, name: string, set: (type: TypeChoice) => void)}
	<select class={small} aria-label={`Tipe data ${name}`} {value} onchange={(e) => set(e.currentTarget.value as TypeChoice)}>
		{#each TYPES as group (group.name)}
			<optgroup label={group.name}>{#each group.items as k (k.id)}<option value={k.id}>{k.name}</option>{/each}</optgroup>
		{/each}
	</select>
{/snippet}
{#snippet problem(text: string | undefined)}
	{#if text}<tr><td colspan="9" class="bg-danger-soft px-3 py-2 text-danger"><p role="alert">{text}</p></td></tr>{/if}
{/snippet}

<div class="table-wrap @container">
	<table class="table min-w-[50rem] table-fixed">
		<colgroup><col class="w-8" /><col class="w-34" /><col class="w-36" /><col class="w-15" /><col class="w-24" /><col class="w-24" /><col class="w-14" /><col /><col class="w-16" /></colgroup>
		<thead>
			<tr><th class="cell">#</th><th class="cell">Nama variabel</th><th class="cell">Tipe data</th><th class="cell">Lebar</th><th class="cell">Min</th><th class="cell">Maks</th><th class="cell">Wajib</th><th class="cell">Teks pertanyaan</th><th class="cell"><span class="sr-only">Tindakan</span></th></tr>
		</thead>
		<tbody bind:this={body}>
			{#each rows as { question, variable: v, index } (v.id)}
				{const type = $derived(typeOf(v))}
				<tr class={[open === v.id && 'bg-teal-soft/40']}>
					<td class="cell"><span class="block py-2 text-center text-muted">{index + 1}</span></td>
					<td class="cell"><input class={[small, 'font-mono']} aria-label={`Nama variabel ${index + 1}`} spellcheck="false" autocomplete="off" value={v.code} onchange={(e) => rename(v, e.currentTarget)} /></td>
					<td class="cell">{#if v.data_type === 'rujukan'}<span class="block py-2">Baris {v.to_roster}</span>{:else}{@render types(type, v.code, (next) => retype(v, next))}{/if}</td>
					{#if type === 'likert'}
						<td class="cell" colspan="3">{@render scales(v.code_list ?? '', v.code, (code) => edit(() => setScale(model, v, code)))}</td>
					{:else if isChoice(v.data_type)}
						{const names = $derived(model.code_lists.find((l) => l.code === v.code_list)?.options.map((o) => o.label[lang]).join(', '))}
						<td class="cell" colspan="3"><button type="button" class="link block w-full truncate py-2 text-left" title={names} aria-label={`Ubah pilihan ${v.code}: ${names}`} onclick={() => (open = open === v.id ? null : v.id)}>{names}</button></td>
					{:else}{@render limits(type, pending[v.id] ?? limitTexts(v), v.code, (field, value) => limit(v, field, value))}{/if}
					<td class="cell"><span class="grid min-h-9 place-items-center"><input type="checkbox" aria-label={`${v.code} wajib dijawab`} checked={question.required} onchange={(e) => edit(() => (question.required = e.currentTarget.checked))} /></span></td>
					<td class="cell"><input class={small} aria-label={`Teks pertanyaan ${v.code}`} value={question.text.interview[lang] ?? ''} oninput={(e) => edit(() => (question.text.interview[lang] = e.currentTarget.value))} /></td>
					<td class="cell">
						<div class="flex justify-end">
							<button type="button" class="link px-1 py-2" aria-expanded={open === v.id} aria-label={`Rincian ${v.code}`} onclick={() => (open = open === v.id ? null : v.id)}>{open === v.id ? 'Tutup' : 'Rinci'}</button>
						</div>
					</td>
				</tr>
				{@render problem(problems[v.id])}
				{#if open === v.id}
					<tr class="hover:bg-transparent!">
						<td colspan="9" class="p-0!">
							<!-- Stays in view while the table is scrolled sideways. -->
							<div class="sticky left-0 w-[100cqw]">
								<QuestionEditor {model} {question} variable={v} variables={model.variables.filter((x) => x.code !== v.code && (!x.roster || x.roster === block.roster))} {edit} />
								<div class="flex flex-wrap gap-2 px-4 pb-4">
									<button type="button" class="btn" disabled={index === 0} onclick={() => move(index, -1)}><ArrowUp size={16} />Naikkan</button>
									<button type="button" class="btn" disabled={index === block.questions.length - 1} onclick={() => move(index, 1)}><ArrowDown size={16} />Turunkan</button>
									<button type="button" class="btn btn-danger" disabled={labelled === v.code} onclick={() => remove(index, v.code)}>Hapus variabel</button>
								</div>
							</div>
						</td>
					</tr>
				{/if}
			{/each}

			{#each drafts ?? [] as d, i (d.key)}
				{const name = $derived(d.code || `baru ${i + 1}`)}
				<tr class="bg-blush/50" onkeydown={enter}>
					<td class="cell"><span class="block py-2 text-center text-muted">{rows.length + i + 1}</span></td>
					<td class="cell"><input data-new class={[small, 'font-mono']} aria-label={`Nama variabel baru ${i + 1}`} placeholder={i || rows.length ? '' : 'provinsi'} spellcheck="false" autocomplete="off" bind:value={d.code} /></td>
					<td class="cell">{@render types(d.type, name, (next) => (d.type = next))}</td>
					{#if d.type === 'likert'}
						<td class="cell" colspan="3">{@render scales(d.scale, name, (code) => (d.scale = code))}</td>
					{:else if isChoice(d.type)}
						<td class="cell" colspan="3"><input class={small} aria-label={`Pilihan ${name}, dipisahkan koma`} placeholder="Ya, Tidak" bind:value={d.options} /></td>
					{:else}{@render limits(d.type, d, name, (field, value) => (d[field] = value))}{/if}
					<td class="cell"><span class="grid min-h-9 place-items-center"><input type="checkbox" aria-label={`${name} wajib dijawab`} bind:checked={d.required} /></span></td>
					<td class="cell"><input class={small} aria-label={`Teks pertanyaan ${name}`} placeholder="Kosong: sama dengan nama" bind:value={d.text} /></td>
					<td class="cell"><div class="flex justify-end"><button type="button" class="link px-1 py-2" aria-label={`Buang baris ${name}`} onclick={() => (drafts = drafts?.filter((x) => x !== d))}>Buang</button></div></td>
				</tr>
				{@render problem(draftProblems[d.key])}
			{/each}
		</tbody>
	</table>
</div>
<div class="mt-3 flex flex-wrap items-center gap-3">
	{#if drafts?.length}<button type="button" class="btn btn-on" disabled={!filled.length} onclick={save}>Simpan {filled.length > 1 ? `${filled.length} variabel` : 'variabel'}</button>{/if}
	<div class="flex items-center gap-2 text-sm">
		<label for="more-rows">Tambah</label>
		<input id="more-rows" class="input w-16 px-2 text-center" type="number" min="1" max="20" bind:value={more} />
		<button type="button" class="btn" onclick={() => (drafts = [...(drafts ?? []), ...Array.from({ length: Math.min(Math.max(Math.trunc(more) || 1, 1), 20) }, blank)])}>baris</button>
	</div>
	{#if filled.length}<p class="hint" role="status">{filled.length} baris belum disimpan.</p>{/if}
</div>
<p class="hint mt-3">Lebar, minimum, dan maksimum boleh kosong. Lebar adalah jumlah huruf untuk teks dan jumlah angka untuk bilangan. Untuk desimal tulis 8,2: 8 angka, 2 di antaranya di belakang koma.</p>

<style>
	.table .cell {
		padding: 0.375rem;
	}
</style>
