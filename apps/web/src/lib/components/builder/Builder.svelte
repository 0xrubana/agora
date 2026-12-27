<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import { parseForm, validCode, writeForm, type FullModel } from '@agora/form-ui';
	import Field from '#lib/components/Field.svelte';
	import { addBlock, addQuestion, blockRules, dependents, KINDS, newCode, removeBlock, removeQuestion, takenCodes, tidyScenarios, type Kind } from '#lib/builder.ts';
	import QuestionEditor from './QuestionEditor.svelte';
	import RuleEditor from './RuleEditor.svelte';

	/** Builds the questionnaire block by block. The result is still the same questionnaire text. */
	let { source, onchange, block: at = $bindable(0) }: { source: string; onchange: (source: string) => void; block?: number } = $props();
	// svelte-ignore state_referenced_locally -- remounted every time the text view is left
	const parsed = parseForm(source);
	// svelte-ignore state_referenced_locally
	const comments = source.split('\n').some((l) => l.trim().startsWith('#'));
	let model = $state(parsed as FullModel);
	let open = $state<string | null>(null);
	let problem = $state('');
	let changed = $state(false);

	const lang = $derived(model?.language ?? 'id');
	const index = $derived(Math.min(at, Math.max((model?.blocks.length ?? 0) - 1, 0)));
	const block = $derived(model?.blocks[index]);
	const list = $derived(model?.roster.find((r) => r.code === block?.roster));
	const formulas = $derived(model?.variables.filter((v) => v.formula) ?? []);
	const named = (kind: string) => KINDS.find((k) => k.id === kind)?.name ?? 'Menunjuk baris lain';

	function edit(change: () => void) {
		change();
		tidyScenarios(model);
		changed = true;
		try {
			onchange(writeForm($state.snapshot(model) as FullModel));
			problem = '';
		} catch (e) {
			problem = `Not saved: ${e instanceof Error ? e.message : 'a formula has a syntax error.'}`;
		}
	}
	function move<T>(items: T[], from: number, by: number) {
		const [item] = items.splice(from, 1);
		if (item !== undefined) items.splice(from + by, 0, item);
	}
	function warning(code: string) {
		const { rules, questions } = dependents(model, code);
		return [
			'Hapus pertanyaan ini?',
			rules.length && `Rule ${rules.map((r) => r.code).join(', ')} memakainya dan ikut dihapus.`,
			questions.length && `${questions.length} pertanyaan lain yang bergantung padanya akan selalu ditanyakan.`
		]
			.filter(Boolean)
			.join('\n\n');
	}

	let adding = $state<'tanya' | 'blok' | null>(null);
	const newBlock = $derived(adding === 'blok' || !block);
	let text = $state('');
	/** Empty while the code still follows the question text. */
	let typed = $state('');
	let kind = $state<Kind>('teks');
	let required = $state(true);
	let shape = $state<'sekali' | 'daftar' | 'tiap'>('sekali');
	let roster = $state('');
	const code = $derived(typed || (text.trim() ? newCode(text, takenCodes(model)) : ''));
	const codeProblem = $derived(!code ? '' : !validCode(code) ? 'Pakai huruf, angka, dan garis bawah, tanpa spasi.' : takenCodes(model).includes(code) ? 'This code is already in use.' : '');

	function begin(what: typeof adding) {
		adding = what;
		text = typed = roster = '';
		kind = 'teks';
		required = true;
		shape = 'sekali';
	}
	function select(next: number) {
		at = next;
		open = null;
		adding = null;
	}
	function saveBlock(e: SubmitEvent) {
		e.preventDefault();
		edit(() => addBlock(model, text.trim(), shape, shape === 'tiap' ? roster || (model.roster[0]?.code ?? '') : roster.trim()));
		select(model.blocks.length - 1);
		begin('tanya');
	}
	function saveQuestion(e: SubmitEvent) {
		e.preventDefault();
		if (codeProblem || !code) return;
		const added = code;
		edit(() => addQuestion(model, model.blocks[index]!, text.trim(), kind, added, required));
		open = model.variables.find((v) => v.code === added)?.id ?? null;
		adding = null;
	}
</script>

{#if !parsed}
	<div class="p-5"><p class="alert">Teks kuesioner masih salah tulis, jadi belum bisa ditampilkan di sini. Perbaiki dulu di tampilan teks.</p></div>
{:else}
	<div class="flex h-full flex-col bg-blush/50">
		{#if model.blocks.length}
			<nav class="flex gap-2 overflow-x-auto border-b border-line bg-white p-3" aria-label="Blok pertanyaan">
				{#each model.blocks as b, i (b.id)}
					<button type="button" class={['btn max-w-60 shrink-0 px-3', !newBlock && i === index && 'btn-on']} aria-current={!newBlock && i === index ? 'step' : undefined} onclick={() => select(i)}>
						<span class="truncate">{i + 1}. {b.title[lang]}</span><span class="badge">{b.questions.length}</span>
					</button>
				{/each}
				<button type="button" class={['btn shrink-0 border-dashed', newBlock && 'btn-on']} onclick={() => begin('blok')}>Tambah blok</button>
			</nav>
		{/if}

		<div class="min-h-0 flex-1 overflow-y-auto p-4 sm:p-5">
			{#if comments && !changed}<p class="alert mb-4">Teks kuesioner ini punya komentar. Komentar itu hilang begitu Anda mengubah sesuatu di sini.</p>{/if}
			{#if problem}<p class="alert alert-danger mb-4" role="alert">{problem}</p>{/if}

			{#if newBlock}
				<form class="card grid gap-5" onsubmit={saveBlock}>
					<div>
						<h2>{model.blocks.length ? `Blok ${model.blocks.length + 1}` : 'Buat blok pertama'}</h2>
						<p class="mt-1 text-muted">Blok mengelompokkan pertanyaan yang sejenis. Setelah blok dibuat, isi pertanyaan dan rule validasinya, lalu lanjut ke blok berikutnya.</p>
					</div>
					<Field label="Judul blok" required bind:value={text} placeholder="Pengenalan tempat" />
					<fieldset>
						<legend class="label">Ditanyakan</legend>
						<label class="choice"><input type="radio" value="sekali" bind:group={shape} />Sekali untuk setiap dokumen</label>
						<label class="choice"><input type="radio" value="daftar" bind:group={shape} />Berulang, dan pengisi menambah barisnya sendiri</label>
						{#if model.roster.length}<label class="choice"><input type="radio" value="tiap" bind:group={shape} />Berulang untuk daftar yang sudah ada</label>{/if}
					</fieldset>
					{#if shape === 'daftar'}<Field label="Yang didaftar" required bind:value={roster} placeholder="Anggota keluarga" />
					{:else if shape === 'tiap'}
						<label class="grid gap-1.5"><span class="label">Daftar</span><select class="input" bind:value={roster}>{#each model.roster as r (r.code)}<option value={r.code}>{r.label[lang]}</option>{/each}</select></label>
					{/if}
					<div class="flex gap-2"><button class="btn btn-on">Buat blok</button>{#if model.blocks.length}<button type="button" class="btn" onclick={() => (adding = null)}>Batal</button>{/if}</div>
				</form>
			{:else if block}
				<div class="mb-1 flex items-center gap-1">
					<input class="min-h-11 w-full rounded-lg border border-transparent bg-transparent px-2 text-lg font-bold hover:border-control focus:border-teal focus:bg-white" aria-label="Judul blok" value={block.title[lang] ?? ''} oninput={(e) => edit(() => (block.title[lang] = e.currentTarget.value))} />
					{@render mover('blok ini', index, model.blocks.length, (by) => {
						edit(() => move(model.blocks, index, by));
						at = index + by;
					})}
					<button
						type="button"
						class="link px-2 text-sm text-danger"
						onclick={() => {
							if (!confirm(`Hapus blok ${block.title[lang]} beserta pertanyaannya? Rule yang memakai pertanyaan itu ikut dihapus.`)) return;
							edit(() => removeBlock(model, index));
							select(Math.max(index - 1, 0));
						}}>Hapus</button
					>
				</div>
				{#if list}<p class="hint px-2">{block.block_mode === 'daftar_baris' ? `Daftar ${(list.label[lang] ?? '').toLowerCase()}, barisnya ditambah pengisi` : `Ditanyakan untuk setiap ${(list.label[lang] ?? '').toLowerCase()}`}</p>{/if}

				<section class="mt-5" aria-labelledby="judul-pertanyaan">
					<h2 id="judul-pertanyaan" class="mb-2 text-base">Pertanyaan</h2>
					<ol class="grid gap-2">
						{#each block.questions as q, i (q.variable)}
							{const v = $derived(model.variables.find((x) => x.code === q.variable))}
							{#if v}
								<li class={['rounded-xl border bg-white', open === v.id ? 'border-teal' : 'border-line']}>
									<div class="flex items-center gap-1 pr-2">
										<button type="button" class="min-w-0 flex-1 px-4 py-3 text-left" aria-expanded={open === v.id} onclick={() => (open = open === v.id ? null : v.id)}>
											<span class="font-semibold">{i + 1}. {q.text.interview[lang]}</span><br />
											<span class="hint"><code>{v.code}</code>, {named(v.data_type).toLowerCase()}{q.required ? ', wajib' : ''}{q.visible_if ? `, bila ${q.visible_if}` : ''}</span>
										</button>
										{@render mover('pertanyaan', i, block.questions.length, (by) => edit(() => move(block.questions, i, by)))}
									</div>
									{#if open === v.id}
										<QuestionEditor {model} question={q} variable={v} variables={model.variables.filter((x) => x.code !== v.code && (!x.roster || x.roster === block.roster))} {edit} />
										<div class="px-4 pb-4"><button type="button" class="btn btn-danger" disabled={list?.row_label === v.code} onclick={() => confirm(warning(v.code)) && edit(() => removeQuestion(model, block, i))}>Hapus pertanyaan</button></div>
									{/if}
								</li>
							{/if}
						{/each}
					</ol>
					{#if adding === 'tanya'}
						<form class="mt-2 grid gap-4 rounded-xl border border-teal bg-white p-4" onsubmit={saveQuestion}>
							<Field label="Pertanyaan" required bind:value={text} placeholder="Provinsi" />
							<Field label="Variabel" required value={code} spellcheck="false" autocomplete="off" oninput={(e) => (typed = e.currentTarget.value.trim())} hint={codeProblem || 'Menjadi nama kolom data. Terisi sendiri dari pertanyaan, dan boleh diubah.'} aria-invalid={!!codeProblem} />
							<fieldset><legend class="label mb-2">Tipe data</legend><div class="flex flex-wrap gap-2">{#each KINDS as k (k.id)}<button type="button" class={['btn min-h-9 px-3', kind === k.id && 'btn-on']} aria-pressed={kind === k.id} onclick={() => (kind = k.id)}>{k.name}</button>{/each}</div></fieldset>
							<label class="choice"><input type="checkbox" bind:checked={required} />Wajib dijawab</label>
							<div class="flex gap-2"><button class="btn btn-on">Simpan pertanyaan</button><button type="button" class="btn" onclick={() => (adding = null)}>Batal</button></div>
						</form>
					{:else}<button type="button" class="btn mt-2 w-full border-dashed" onclick={() => begin('tanya')}>Tambah pertanyaan</button>{/if}
				</section>

				<section class="mt-8" aria-labelledby="judul-rule">
					<h2 id="judul-rule" class="text-base">Rule validasi</h2>
					{#if block.questions.length}
						{#key block.id}<RuleEditor {model} {block} rules={blockRules(model, index)} {edit} />{/key}
					{:else}<p class="hint mt-1">Buat pertanyaan dulu, lalu tentukan jawaban seperti apa yang salah.</p>{/if}
				</section>

				{#if block.questions.length && adding !== 'tanya'}
					<div class="mt-8 flex justify-end border-t border-line pt-4">
						{#if index < model.blocks.length - 1}<button type="button" class="btn btn-on" onclick={() => select(index + 1)}>Lanjut ke blok {index + 2}</button>
						{:else}<button type="button" class="btn btn-on" onclick={() => begin('blok')}>Lanjut, buat blok berikutnya</button>{/if}
					</div>
				{/if}
			{/if}

			<details class="mt-8">
				<summary class="text-sm font-semibold text-teal">Pengaturan kuesioner</summary>
				<div class="mt-3 grid gap-4">
					<Field label="Judul kuesioner" value={model.title[lang] ?? ''} oninput={(e) => edit(() => (model.title[lang] = e.currentTarget.value))} />
					{#each formulas as v (v.id)}
						<Field label={`Dihitung otomatis: ${v.label[lang] ?? v.code}`} value={v.formula} class="input font-mono text-sm" spellcheck="false" onchange={(e) => edit(() => (v.formula = e.currentTarget.value))} />
					{/each}
				</div>
			</details>
		</div>
	</div>
{/if}

{#snippet mover(what: string, position: number, count: number, go: (by: number) => void)}
	<button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg hover:bg-teal-soft disabled:opacity-30" aria-label={`Naikkan ${what}`} disabled={position === 0} onclick={() => go(-1)}><ArrowUp size={16} /></button>
	<button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg hover:bg-teal-soft disabled:opacity-30" aria-label={`Turunkan ${what}`} disabled={position === count - 1} onclick={() => go(1)}><ArrowDown size={16} /></button>
{/snippet}
