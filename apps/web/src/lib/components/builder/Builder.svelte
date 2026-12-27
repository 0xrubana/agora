<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import { parseForm, writeForm, type FullModel } from '@agora/form-ui';
	import Field from '#lib/components/Field.svelte';
	import { addBlock, blockRules, removeBlock, tidyScenarios } from '#lib/builder.ts';
	import VariableTable, { type Draft } from './VariableTable.svelte';
	import RuleEditor from './RuleEditor.svelte';

	/** Builds the questionnaire block by block. The result is still the same questionnaire text. */
	let { source, onchange, block: at = $bindable(0) }: { source: string; onchange: (source: string) => void; block?: number } = $props();
	// svelte-ignore state_referenced_locally -- remounted every time the text view is left
	const parsed = parseForm(source);
	// svelte-ignore state_referenced_locally
	const comments = source.split('\n').some((l) => l.trim().startsWith('#'));
	let model = $state(parsed as FullModel);
	let problem = $state('');
	let changed = $state(false);

	const lang = $derived(model?.language ?? 'id');
	const index = $derived(Math.min(at, Math.max((model?.blocks.length ?? 0) - 1, 0)));
	const block = $derived(model?.blocks[index]);
	const list = $derived(model?.roster.find((r) => r.code === block?.roster));
	const formulas = $derived(model?.variables.filter((v) => v.formula) ?? []);

	function edit(change: () => void) {
		change();
		tidyScenarios(model);
		changed = true;
		try {
			onchange(writeForm($state.snapshot(model) as FullModel));
			problem = '';
		} catch (e) {
			problem = `Belum tersimpan: ${e instanceof Error ? e.message : 'rumus salah tulis.'}`;
		}
	}
	function move<T>(items: T[], from: number, by: number) {
		const [item] = items.splice(from, 1);
		if (item !== undefined) items.splice(from + by, 0, item);
	}
	let adding = $state(false);
	const newBlock = $derived(adding || !block);
	let text = $state('');
	let shape = $state<'sekali' | 'daftar' | 'tiap'>('sekali');
	let roster = $state('');
	let order = $state('serial');
	/** Rows not saved yet, per block, so that opening another block does not lose them. */
	let drafts = $state<Record<string, Draft[] | undefined>>({});

	function begin() {
		adding = true;
		text = roster = '';
		shape = 'sekali';
		order = 'serial';
	}
	function select(next: number) {
		at = next;
		adding = false;
	}
	function saveBlock(e: SubmitEvent) {
		e.preventDefault();
		edit(() => addBlock(model, text.trim(), shape, shape === 'tiap' ? roster || (model.roster[0]?.code ?? '') : roster.trim(), order === 'paralel'));
		select(model.blocks.length - 1);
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
				<button type="button" class={['btn shrink-0 border-dashed', newBlock && 'btn-on']} onclick={() => begin()}>Tambah blok</button>
			</nav>
		{/if}

		<div class="min-h-0 flex-1 overflow-y-auto p-4 sm:p-5">
			{#if comments && !changed}<p class="alert mb-4">Teks kuesioner ini punya komentar. Komentar itu hilang begitu Anda mengubah sesuatu di sini.</p>{/if}
			{#if problem}<p class="alert alert-danger mb-4" role="alert">{problem}</p>{/if}

			{#if newBlock}
				<form class="card grid gap-5" onsubmit={saveBlock}>
					<div>
						<h2>{model.blocks.length ? `Blok ${model.blocks.length + 1}` : 'Buat blok pertama'}</h2>
						<p class="mt-1 text-muted">Blok mengelompokkan pertanyaan yang sejenis. Setelah blok dibuat, isi variabel dan rule validasinya, lalu lanjut ke blok berikutnya.</p>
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
					{#if shape !== 'sekali'}{@render orders(order, (next) => (order = next))}{/if}
					<div class="flex gap-2"><button class="btn btn-on">Buat blok</button>{#if model.blocks.length}<button type="button" class="btn" onclick={() => (adding = false)}>Batal</button>{/if}</div>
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
				{#if list}<p class="hint px-2">{block.block_mode === 'daftar_baris' ? `Daftar ${(list.label[lang] ?? '').toLowerCase()}, barisnya ditambah pengisi` : `Ditanyakan untuk setiap ${(list.label[lang] ?? '').toLowerCase()}`}</p>
					<div class="mt-3 px-2">{@render orders(block.fill_order ?? 'serial', (next) => edit(() => (block.fill_order = next === 'paralel' ? next : undefined)))}</div>
				{/if}

				<section class="mt-5" aria-labelledby="judul-pertanyaan">
					<h2 id="judul-pertanyaan" class="mb-2 text-base">Variabel dan pertanyaan</h2>
					{#key block.id}<VariableTable {model} {block} {edit} bind:drafts={drafts[block.id]} />{/key}
				</section>

				<section class="mt-8" aria-labelledby="judul-rule">
					<h2 id="judul-rule" class="text-base">Rule validasi</h2>
					{#if block.questions.length}
						{#key block.id}<RuleEditor {model} {block} rules={blockRules(model, index)} {edit} />{/key}
					{:else}<p class="hint mt-1">Buat variabel dulu, lalu tentukan jawaban seperti apa yang salah.</p>{/if}
				</section>

				{#if block.questions.length}
					<div class="mt-8 flex justify-end border-t border-line pt-4">
						{#if index < model.blocks.length - 1}<button type="button" class="btn btn-on" onclick={() => select(index + 1)}>Lanjut ke blok {index + 2}</button>
						{:else}<button type="button" class="btn btn-on" onclick={() => begin()}>Lanjut, buat blok berikutnya</button>{/if}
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

{#snippet orders(value: string, set: (next: string) => void)}
	<fieldset>
		<legend class="label">Urutan pengisian</legend>
		<label class="choice"><input type="radio" name="fill-order" value="serial" checked={value === 'serial'} onchange={() => set('serial')} /><span>Serial: semua pertanyaan untuk satu orang atau baris, lalu lanjut ke berikutnya</span></label>
		<label class="choice"><input type="radio" name="fill-order" value="paralel" checked={value === 'paralel'} onchange={() => set('paralel')} /><span>Paralel: satu pertanyaan untuk semua orang atau baris, lalu lanjut ke pertanyaan berikutnya</span></label>
	</fieldset>
{/snippet}
{#snippet mover(what: string, position: number, count: number, go: (by: number) => void)}
	<button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg hover:bg-teal-soft disabled:opacity-30" aria-label={`Naikkan ${what}`} disabled={position === 0} onclick={() => go(-1)}><ArrowUp size={16} /></button>
	<button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg hover:bg-teal-soft disabled:opacity-30" aria-label={`Turunkan ${what}`} disabled={position === count - 1} onclick={() => go(1)}><ArrowDown size={16} /></button>
{/snippet}
