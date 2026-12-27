<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import { parseForm, writeForm, type ModelLengkap } from '@agora/form-ui';
	import Field from '#lib/components/Field.svelte';
	import { addBlock, addQuestion, dependents, KINDS, removeBlock, removeQuestion, tidyScenarios, type Kind } from '#lib/builder.ts';
	import QuestionEditor from './QuestionEditor.svelte';
	import RuleEditor from './RuleEditor.svelte';

	/** Menyusun kuesioner lewat formulir. Hasilnya tetap teks kuesioner yang sama. */
	let { source, onchange }: { source: string; onchange: (source: string) => void } = $props();
	// svelte-ignore state_referenced_locally -- dipasang ulang setiap kali beralih dari tampilan teks
	const parsed = parseForm(source);
	// svelte-ignore state_referenced_locally
	const comments = source.split('\n').some((l) => l.trim().startsWith('#'));
	let model = $state(parsed as ModelLengkap);
	let part = $state<'pertanyaan' | 'aturan'>('pertanyaan');
	let open = $state<string | null>(null);
	let problem = $state('');
	let changed = $state(false);

	const lang = $derived(model?.bahasa ?? 'id');
	const formulas = $derived(model?.variabel.filter((v) => v.rumus) ?? []);
	const named = (kind: string) => KINDS.find((k) => k.id === kind)?.name ?? 'Menunjuk baris lain';

	function edit(change: () => void) {
		change();
		tidyScenarios(model);
		changed = true;
		try {
			onchange(writeForm($state.snapshot(model) as ModelLengkap));
			problem = '';
		} catch (e) {
			problem = `Belum tersimpan: ${e instanceof Error ? e.message : 'rumus salah tulis.'}`;
		}
	}
	function move<T>(items: T[], index: number, by: number) {
		const [item] = items.splice(index, 1);
		if (item !== undefined) items.splice(index + by, 0, item);
	}

	function warning(code: string) {
		const { rules, questions } = dependents(model, code);
		return [
			'Hapus pertanyaan ini?',
			rules.length && `Aturan ${rules.map((r) => r.kode).join(', ')} memakainya dan ikut dihapus.`,
			questions.length && `${questions.length} pertanyaan lain yang bergantung padanya akan selalu ditanyakan.`
		]
			.filter(Boolean)
			.join('\n\n');
	}

	let adding = $state<number | 'blok' | null>(null);
	let text = $state('');
	let kind = $state<Kind>('pilihan');
	let shape = $state<'sekali' | 'daftar' | 'tiap'>('sekali');
	let roster = $state('');
	function begin(where: typeof adding) {
		adding = where;
		text = '';
		roster = '';
		shape = 'sekali';
	}
	function finish(e: SubmitEvent) {
		e.preventDefault();
		const at = adding;
		edit(() => {
			if (at === 'blok') addBlock(model, text.trim(), shape, shape === 'tiap' ? roster || (model.roster[0]?.kode ?? '') : roster.trim());
			else if (at !== null && model.blok[at]) addQuestion(model, model.blok[at], text.trim(), kind);
		});
		if (at !== 'blok') open = model.variabel.find((v) => v.label[lang] === text.trim())?.id ?? null;
		adding = null;
	}
</script>

{#if !parsed}
	<div class="p-5"><p class="alert">Teks kuesioner masih salah tulis, jadi belum bisa ditampilkan di sini. Perbaiki dulu di tampilan teks.</p></div>
{:else}
	<div class="h-full overflow-y-auto bg-blush/50 p-4 sm:p-5">
		<div class="mb-5 flex flex-wrap gap-2">
			<button type="button" class={['btn', part === 'pertanyaan' && 'btn-on']} aria-pressed={part === 'pertanyaan'} onclick={() => (part = 'pertanyaan')}>Pertanyaan</button>
			<button type="button" class={['btn', part === 'aturan' && 'btn-on']} aria-pressed={part === 'aturan'} onclick={() => (part = 'aturan')}>Aturan pemeriksaan ({model.rule.length})</button>
		</div>
		{#if comments && !changed}<p class="alert mb-4">Teks kuesioner ini punya komentar. Komentar itu hilang begitu Anda mengubah sesuatu di sini.</p>{/if}
		{#if problem}<p class="alert alert-danger mb-4" role="alert">{problem}</p>{/if}

		{#if part === 'aturan'}
			<RuleEditor {model} {edit} />
		{:else}
			<div class="mb-6"><Field label="Judul kuesioner" value={model.judul[lang] ?? ''} oninput={(e) => edit(() => (model.judul[lang] = e.currentTarget.value))} /></div>
			{#each model.blok as block, b (block.id)}
				{const list = $derived(model.roster.find((r) => r.kode === block.roster))}
				<section class="mb-8" aria-label={block.judul[lang]}>
					<div class="mb-2 flex items-center gap-1">
						<input class="min-h-11 w-full rounded-lg border border-transparent bg-transparent px-2 text-lg font-bold hover:border-control focus:border-teal focus:bg-white" aria-label="Judul bagian" value={block.judul[lang] ?? ''} oninput={(e) => edit(() => (block.judul[lang] = e.currentTarget.value))} />
						{@render mover(`bagian ${block.judul[lang]}`, b, model.blok.length, (by) => edit(() => move(model.blok, b, by)))}
						<button type="button" class="link px-2 text-sm text-danger" onclick={() => confirm(`Hapus bagian ${block.judul[lang]} beserta pertanyaannya? Aturan yang memakai pertanyaan itu ikut dihapus.`) && edit(() => removeBlock(model, b))}>Hapus</button>
					</div>
					{#if list}<p class="hint mb-2 px-2">{block.cara === 'daftar_baris' ? `Daftar ${(list.label[lang] ?? '').toLowerCase()}, barisnya ditambah pengisi` : `Ditanyakan untuk setiap ${(list.label[lang] ?? '').toLowerCase()}`}</p>{/if}
					<ul class="grid gap-2">
						{#each block.pertanyaan as q, i (q.variabel)}
							{const v = $derived(model.variabel.find((x) => x.kode === q.variabel))}
							{#if v}
								<li class={['rounded-xl border bg-white', open === v.id ? 'border-teal' : 'border-line']}>
									<div class="flex items-center gap-1 pr-2">
										<button type="button" class="min-w-0 flex-1 px-4 py-3 text-left" aria-expanded={open === v.id} onclick={() => (open = open === v.id ? null : v.id)}>
											<span class="font-semibold">{q.teks.wawancara[lang]}</span><br />
											<span class="hint">{named(v.tipe)}{q.wajib ? ', wajib' : ''}{q.tampil_bila ? `, bila ${q.tampil_bila}` : ''}</span>
										</button>
										{@render mover('pertanyaan', i, block.pertanyaan.length, (by) => edit(() => move(block.pertanyaan, i, by)))}
									</div>
									{#if open === v.id}
										<QuestionEditor {model} question={q} variable={v} variables={model.variabel.filter((x) => x.kode !== v.kode && (!x.roster || x.roster === block.roster))} {edit} />
										<div class="px-4 pb-4"><button type="button" class="btn btn-danger" disabled={list?.label_baris === v.kode} onclick={() => confirm(warning(v.kode)) && edit(() => removeQuestion(model, block, i))}>Hapus pertanyaan</button></div>
									{/if}
								</li>
							{/if}
						{/each}
					</ul>
					{#if adding === b}
						<form class="mt-2 grid gap-4 rounded-xl border border-teal bg-white p-4" onsubmit={finish}>
							<!-- svelte-ignore a11y_autofocus -- pengguna baru saja meminta kolom ini -->
							<Field label="Pertanyaan baru" required autofocus bind:value={text} placeholder="Berapa umur {'{nama}'}?" />
							<fieldset><legend class="label mb-2">Jenis jawaban</legend><div class="flex flex-wrap gap-2">{#each KINDS as k (k.id)}<button type="button" class={['btn min-h-9 px-3', kind === k.id && 'btn-on']} aria-pressed={kind === k.id} onclick={() => (kind = k.id)}>{k.name}</button>{/each}</div></fieldset>
							<div class="flex gap-2"><button class="btn btn-on">Tambah</button><button type="button" class="btn" onclick={() => (adding = null)}>Batal</button></div>
						</form>
					{:else}<button type="button" class="btn mt-2 w-full border-dashed" onclick={() => begin(b)}>Tambah pertanyaan</button>{/if}
				</section>
			{/each}

			{#if adding === 'blok'}
				<form class="grid gap-4 rounded-xl border border-teal bg-white p-4" onsubmit={finish}>
					<Field label="Judul bagian" required bind:value={text} />
					<fieldset>
						<legend class="label">Ditanyakan</legend>
						<label class="choice"><input type="radio" value="sekali" bind:group={shape} />Sekali untuk setiap dokumen</label>
						<label class="choice"><input type="radio" value="daftar" bind:group={shape} />Berulang, dan pengisi menambah barisnya sendiri</label>
						{#if model.roster.length}<label class="choice"><input type="radio" value="tiap" bind:group={shape} />Berulang untuk daftar yang sudah ada</label>{/if}
					</fieldset>
					{#if shape === 'daftar'}<Field label="Yang didaftar" required bind:value={roster} placeholder="Anggota keluarga" />
					{:else if shape === 'tiap'}
						<label class="grid gap-1.5"><span class="label">Daftar</span><select class="input" bind:value={roster}>{#each model.roster as r (r.kode)}<option value={r.kode}>{r.label[lang]}</option>{/each}</select></label>
					{/if}
					<div class="flex gap-2"><button class="btn btn-on">Tambah bagian</button><button type="button" class="btn" onclick={() => (adding = null)}>Batal</button></div>
				</form>
			{:else}<button type="button" class="btn w-full" onclick={() => begin('blok')}>Tambah bagian</button>{/if}

			{#if formulas.length}
				<section class="mt-8">
					<h2>Dihitung otomatis</h2>
					<ul class="mt-2 grid gap-3">
						{#each formulas as v (v.id)}<li class="rounded-xl border border-line bg-white p-4"><Field label={v.label[lang] ?? v.kode} value={v.rumus} class="input font-mono text-sm" spellcheck="false" onchange={(e) => edit(() => (v.rumus = e.currentTarget.value))} /></li>{/each}
					</ul>
				</section>
			{/if}
		{/if}
	</div>
{/if}

{#snippet mover(what: string, index: number, count: number, go: (by: number) => void)}
	<button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg hover:bg-teal-soft disabled:opacity-30" aria-label={`Naikkan ${what}`} disabled={index === 0} onclick={() => go(-1)}><ArrowUp size={16} /></button>
	<button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg hover:bg-teal-soft disabled:opacity-30" aria-label={`Turunkan ${what}`} disabled={index === count - 1} onclick={() => go(1)}><ArrowDown size={16} /></button>
{/snippet}
