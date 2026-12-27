<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Engine } from './engine.ts';
	import QuestionField from './QuestionField.svelte';
	import { uuid } from './events.ts';
	import type { Answers, Answer, MediaStore, Mode, Model, Change, Message, Variable, VisibleQuestion } from './types.ts';

	let {
		engine,
		model,
		answers = $bindable(),
		mode = 'mandiri',
		readonly = false,
		onchange,
		onsubmit,
		media,
		busy = false,
		extra,
		block = $bindable(0)
	}: {
		engine: Engine;
		model: Model;
		answers: Answers;
		mode?: Mode;
		readonly?: boolean;
		/** Called for every change, so it can be sent as an event. */
		onchange?: (change: Change) => void;
		onsubmit?: () => void;
		/** Without this, photo and file questions only show a note. */
		media?: MediaStore;
		busy?: boolean;
		/** Extra content below a question, for example supervisor notes. */
		extra?: Snippet<[string, string | null]>;
		/** Index of the open block. */
		block?: number;
	} = $props();

	const uid = $props.id();
	let row = $state<string | null>(null);
	let reviewed = $state(false);

	// Blocks can disappear while the questionnaire is being designed.
	const current = $derived(Math.min(block, Math.max(model.blocks.length - 1, 0)));
	const view = $derived(engine.view(answers, { mode, block: current, row }));
	const active = $derived(view.active);
	const info = $derived(model.blocks[current]);
	const roster = $derived(model.roster.find((r) => r.code === info?.roster));
	const variables = $derived(new Map(model.variables.map((v) => [v.id, v])));
	const t = (text: Record<string, string> | undefined) => text?.[model.language] ?? '';

	const messagesAt = (id: string, key: string | null): Message[] =>
		view.messages.filter(
			(p) => p.anchor === id && (p.row ?? key) === key && (p.when === 'mengisi' || reviewed)
		);

	function answerOf(id: string, key: string | null): Answer | undefined {
		if (!roster) return answers.values[id];
		return answers.rows[roster.id]?.find((r) => r.key === key)?.values[id];
	}

	function setAnswer(id: string, key: string | null, answer: Answer | undefined) {
		const values = roster ? answers.rows[roster.id]?.find((r) => r.key === key)?.values : answers.values;
		if (!values) return;
		if (answer) values[id] = answer;
		else delete values[id];
		onchange?.({ kind: 'jawab', roster: roster?.id ?? null, row: roster ? key : null, variable: id, answer: answer ?? null });
	}

	function setReason(key: string, text: string) {
		answers.reasons[key] = text;
		onchange?.({ kind: 'alasan', key, text });
	}

	function addRow() {
		if (!roster) return;
		const key = uuid();
		// Read again after creation: the result of `??=` is a raw array that Svelte does not track.
		answers.rows[roster.id] ??= [];
		answers.rows[roster.id]?.push({ key, values: {} });
		onchange?.({ kind: 'tambah_baris', roster: roster.id, row: key });
		row = key;
	}

	function removeRow(key: string) {
		if (!roster) return;
		const rows = answers.rows[roster.id];
		const label = active?.rows.find((r) => r.key === key)?.label;
		if (!rows || !confirm(`Hapus ${label} beserta semua jawabannya?`)) return;
		rows.splice(
			rows.findIndex((r) => r.key === key),
			1
		);
		onchange?.({ kind: 'hapus_baris', roster: roster.id, row: key });
		row = null;
	}

	function open(index: number, key: string | null = null) {
		block = index;
		row = key;
	}

	const parts = $derived(
		model.blocks.map((b, index) => {
			const s = view.blocks[index];
			const state = s?.errors ? `${s.errors} perlu diperbaiki` : s?.missing ? `kurang ${s.missing}` : s?.answered ? 'lengkap' : '';
			return { id: b.id, index, title: t(b.title), state, bad: !!s?.errors };
		})
	);
	type Item = { q: VisibleQuestion; variable: Variable; key: string | null };
	const item = (q: VisibleQuestion, key: string | null): Item[] => {
		const variable = variables.get(q.id);
		return variable ? [{ q, variable, key }] : [];
	};
	const questions = $derived((active?.questions ?? []).flatMap((q) => item(q, active?.key ?? null)));
	const parallel = $derived(!!roster && info?.fill_order === 'paralel');
	/** One group per question, holding every row it applies to. */
	const groups = $derived(
		(parallel ? (info?.questions ?? []) : []).flatMap(({ variable: code }) => {
			const variable = model.variables.find((v) => v.code === code);
			const items = (active?.grid ?? []).flatMap((r) => r.questions.filter((q) => q.id === variable?.id).flatMap((q) => item(q, r.key)));
			return variable && items.length ? [{ variable, items }] : [];
		})
	);

	const problems = $derived(
		view.messages.filter((p) => p.level === 'galat' || (p.ask_reason && !answers.reasons[p.key]?.trim()))
	);
</script>

{#snippet state(r: { missing: number; errors: number })}
	{#if r.errors}<span class="badge badge-danger">perbaiki</span>{:else if r.missing}<span class="badge">kurang {r.missing}</span>{/if}
{/snippet}
{#snippet field({ q, variable, key }: Item)}
	<QuestionField
		{model}
		{variable}
		question={q}
		answer={answerOf(q.id, key)}
		messages={messagesAt(q.id, key)}
		reasons={answers.reasons}
		uid={`${uid}-${key ?? ''}-${q.id}`}
		onanswer={(a) => setAnswer(q.id, key, a)}
		onreason={setReason}
		rowKey={key}
		{media}
		{readonly}
		{extra}
	/>
{/snippet}

{#if info && active}
	<div class="grid gap-5">
		<nav class="grid overflow-hidden rounded-lg border border-line bg-white" aria-label="Bagian kuesioner">
			{#each parts as part (part.id)}
				<button
					type="button"
					aria-current={part.index === current ? 'step' : undefined}
					class={['flex min-h-11 items-center justify-between gap-4 border-l-4 px-3 py-2 text-left text-sm', part.index === current ? 'border-teal bg-teal-soft font-semibold' : 'border-transparent hover:bg-blush']}
					onclick={() => open(part.index)}
				>
					{part.title}
					<span class={['shrink-0 text-xs font-medium', part.bad ? 'text-danger' : 'text-muted']}>{part.state}</span>
				</button>
			{/each}
		</nav>

		<h2>{t(info.title)}</h2>
		{#if roster}
			{#if info.block_mode === 'daftar_baris' && roster.concept}<p class="hint max-w-prose">{t(roster.concept)}</p>{/if}
			<div class="flex flex-wrap gap-2">
				{#each active.rows as r (r.key)}
					{#if parallel}
						<span class="inline-flex min-h-11 items-center gap-2 rounded-lg border border-line px-4 text-sm font-semibold">
							{r.label}
							{@render state(r)}
							{#if info.block_mode === 'daftar_baris' && !readonly}<button type="button" class="link text-danger" aria-label={`Hapus ${r.label}`} onclick={() => removeRow(r.key)}>Hapus</button>{/if}
						</span>
					{:else}
						<button type="button" class={['btn', r.key === active.key && 'btn-on']} aria-pressed={r.key === active.key} onclick={() => (row = r.key)}>{r.label}{@render state(r)}</button>
					{/if}
				{/each}
				{#if info.block_mode === 'daftar_baris' && !readonly}
					<button type="button" class="btn border-dashed" onclick={addRow}>Tambah {t(roster.label).toLowerCase()}</button>
				{:else if !active.rows.length}
					<p class="hint">Belum ada {t(roster.label).toLowerCase()}.{readonly ? '' : ' Tambahkan di bagian sebelumnya.'}</p>
				{/if}
			</div>
		{/if}

		{#if parallel}
			{#each groups as { variable, items } (variable.id)}
				<section class="grid min-w-0 gap-4 border-t border-line pt-4" aria-labelledby={`${uid}-${variable.id}`}>
					<h3 class="font-bold" id={`${uid}-${variable.id}`}>{t(variable.label)}</h3>
					{#each items as i (i.key)}{@render field(i)}{/each}
				</section>
			{/each}
		{:else}
			<div class="grid min-w-0 gap-6">
				{#each questions as i (`${i.key}/${i.q.id}`)}{@render field(i)}{/each}
			</div>
		{/if}

		{#if info.block_mode === 'daftar_baris' && active.key && !readonly && !parallel}
			<div><button type="button" class="btn btn-danger" onclick={() => removeRow(active.key ?? '')}>Hapus {active.rows.find((r) => r.key === active.key)?.label}</button></div>
		{/if}

		<div class="flex justify-between gap-3 border-t border-line pt-4">
			<button type="button" class="btn" disabled={current === 0} onclick={() => open(current - 1)}>Kembali</button>
			{#if current < model.blocks.length - 1}
				<button type="button" class={['btn', !readonly && 'btn-primary']} onclick={() => open(current + 1)}>Lanjut</button>
			{:else if !readonly}
				<button type="button" class={['btn', !(reviewed && onsubmit) && 'btn-primary']} onclick={() => (reviewed = true)}>Periksa isian</button>
			{/if}
		</div>

		{#if reviewed && !readonly}
			<section class={['alert grid gap-2', view.can_submit && 'alert-ok']} role="status">
				{#if view.can_submit}
					<p>Isian lengkap dan siap dikirim.</p>
					{#if onsubmit}<div><button type="button" class="btn btn-primary" disabled={busy} onclick={onsubmit}>{busy ? 'Mengirim…' : 'Kirim isian'}</button></div>{/if}
				{:else}
					{#if view.missing}<p>{view.missing} pertanyaan wajib belum dijawab.</p>{/if}
					<ul class="grid list-disc gap-1 pl-5">
						{#each problems as p (p.key)}
							<li>
								{#if p.block !== null}
									<button type="button" class="link text-left" onclick={() => open(p.block ?? 0, p.row)}>{p.row_label ? `${p.row_label}: ` : ''}{p.text}</button>
								{:else}{p.text}{/if}
								{#if p.level !== 'galat'}(perlu alasan){/if}
							</li>
						{/each}
					</ul>
				{/if}
			</section>
		{/if}
	</div>
{:else}
	<p class="hint">Kuesioner ini belum punya blok pertanyaan.</p>
{/if}
