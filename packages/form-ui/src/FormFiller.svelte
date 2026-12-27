<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Engine } from './engine.ts';
	import QuestionField from './QuestionField.svelte';
	import { uuid } from './events.ts';
	import type { Isian, Jawaban, MediaStore, Mode, Model, Perubahan, Pesan } from './types.ts';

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
		extra
	}: {
		engine: Engine;
		model: Model;
		answers: Isian;
		mode?: Mode;
		readonly?: boolean;
		/** Dipanggil untuk setiap perubahan, supaya bisa dikirim sebagai peristiwa. */
		onchange?: (change: Perubahan) => void;
		onsubmit?: () => void;
		/** Tanpa ini, pertanyaan foto dan berkas hanya diberi keterangan. */
		media?: MediaStore;
		busy?: boolean;
		/** Tambahan di bawah pertanyaan, misalnya catatan pengawas. */
		extra?: Snippet<[string, string | null]>;
	} = $props();

	const uid = $props.id();
	let block = $state(0);
	let row = $state<string | null>(null);
	let reviewed = $state(false);

	// Blok bisa berkurang saat kuesioner sedang disusun.
	const current = $derived(Math.min(block, Math.max(model.blok.length - 1, 0)));
	const view = $derived(engine.view(answers, { mode, blok: current, baris: row }));
	const active = $derived(view.aktif);
	const info = $derived(model.blok[current]);
	const roster = $derived(model.roster.find((r) => r.kode === info?.roster));
	const variables = $derived(new Map(model.variabel.map((v) => [v.id, v])));
	const t = (text: Record<string, string> | undefined) => text?.[model.bahasa] ?? '';

	const messagesAt = (id: string): Pesan[] =>
		view.pesan.filter(
			(p) => p.pada === id && (p.baris ?? active?.kunci ?? null) === (active?.kunci ?? null) && (p.waktu === 'mengisi' || reviewed)
		);

	function answerOf(id: string): Jawaban | undefined {
		if (!roster) return answers.nilai[id];
		return answers.baris[roster.id]?.find((r) => r.kunci === active?.kunci)?.nilai[id];
	}

	function setAnswer(id: string, answer: Jawaban | undefined) {
		const values = roster ? answers.baris[roster.id]?.find((r) => r.kunci === active?.kunci)?.nilai : answers.nilai;
		if (!values) return;
		if (answer) values[id] = answer;
		else delete values[id];
		onchange?.({ jenis: 'jawab', roster: roster?.id ?? null, baris: roster ? (active?.kunci ?? null) : null, variabel: id, jawaban: answer ?? null });
	}

	function setReason(key: string, text: string) {
		answers.alasan[key] = text;
		onchange?.({ jenis: 'alasan', kunci: key, teks: text });
	}

	function addRow() {
		if (!roster) return;
		const kunci = uuid();
		// Dibaca ulang setelah dibuat: hasil `??=` adalah larik mentah yang tidak dipantau Svelte.
		answers.baris[roster.id] ??= [];
		answers.baris[roster.id]?.push({ kunci, nilai: {} });
		onchange?.({ jenis: 'tambah_baris', roster: roster.id, baris: kunci });
		row = kunci;
	}

	function removeRow() {
		if (!roster) return;
		const rows = answers.baris[roster.id];
		const label = active?.baris.find((r) => r.kunci === active.kunci)?.label;
		if (!rows || !active || !confirm(`Hapus ${label} beserta semua jawabannya?`)) return;
		rows.splice(
			rows.findIndex((r) => r.kunci === active.kunci),
			1
		);
		onchange?.({ jenis: 'hapus_baris', roster: roster.id, baris: active.kunci ?? '' });
		row = null;
	}

	function open(index: number, key: string | null = null) {
		block = index;
		row = key;
	}

	const parts = $derived(
		model.blok.map((b, index) => {
			const s = view.blok[index];
			const state = s?.galat ? `${s.galat} perlu diperbaiki` : s?.kurang ? `kurang ${s.kurang}` : s?.terjawab ? 'lengkap' : '';
			return { id: b.id, index, title: t(b.judul), state, bad: !!s?.galat };
		})
	);
	const questions = $derived(
		(active?.pertanyaan ?? []).flatMap((q) => {
			const variable = variables.get(q.id);
			return variable ? [{ q, variable }] : [];
		})
	);

	const problems = $derived(
		view.pesan.filter((p) => p.tingkat === 'galat' || (p.minta_alasan && !answers.alasan[p.kunci]?.trim()))
	);
</script>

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

		<h2>{t(info.judul)}</h2>
		{#if roster}
			{#if info.cara === 'daftar_baris' && roster.konsep}<p class="hint max-w-prose">{t(roster.konsep)}</p>{/if}
			<div class="flex flex-wrap gap-2">
				{#each active.baris as r (r.kunci)}
					<button type="button" class={['btn', r.kunci === active.kunci && 'btn-on']} aria-pressed={r.kunci === active.kunci} onclick={() => (row = r.kunci)}>
						{r.label}
						{#if r.galat}<span class="badge badge-danger">perbaiki</span>{:else if r.kurang}<span class="badge">kurang {r.kurang}</span>{/if}
					</button>
				{/each}
				{#if info.cara === 'daftar_baris' && !readonly}
					<button type="button" class="btn border-dashed" onclick={addRow}>Tambah {t(roster.label).toLowerCase()}</button>
				{:else if !active.baris.length}
					<p class="hint">Belum ada {t(roster.label).toLowerCase()}.{readonly ? '' : ' Tambahkan di bagian sebelumnya.'}</p>
				{/if}
			</div>
		{/if}

		<div class="grid min-w-0 gap-6">
			{#each questions as { q, variable } (`${active.kunci}/${q.id}`)}
				<QuestionField
					{model}
					{variable}
					question={q}
					answer={answerOf(q.id)}
					messages={messagesAt(q.id)}
					reasons={answers.alasan}
					uid={`${uid}-${active.kunci ?? ''}-${q.id}`}
					onanswer={(a) => setAnswer(q.id, a)}
					onreason={setReason}
					rowKey={active.kunci}
					{media}
					{readonly}
					{extra}
				/>
			{/each}
		</div>

		{#if info.cara === 'daftar_baris' && active.kunci && !readonly}
			<div><button type="button" class="btn btn-danger" onclick={removeRow}>Hapus {active.baris.find((r) => r.kunci === active.kunci)?.label}</button></div>
		{/if}

		<div class="flex justify-between gap-3 border-t border-line pt-4">
			<button type="button" class="btn" disabled={current === 0} onclick={() => open(current - 1)}>Kembali</button>
			{#if current < model.blok.length - 1}
				<button type="button" class={['btn', !readonly && 'btn-primary']} onclick={() => open(current + 1)}>Lanjut</button>
			{:else if !readonly}
				<button type="button" class={['btn', !(reviewed && onsubmit) && 'btn-primary']} onclick={() => (reviewed = true)}>Periksa isian</button>
			{/if}
		</div>

		{#if reviewed && !readonly}
			<section class={['alert grid gap-2', view.bisa_kirim && 'alert-ok']} role="status">
				{#if view.bisa_kirim}
					<p>Isian lengkap dan siap dikirim.</p>
					{#if onsubmit}<div><button type="button" class="btn btn-primary" disabled={busy} onclick={onsubmit}>{busy ? 'Mengirim…' : 'Kirim isian'}</button></div>{/if}
				{:else}
					{#if view.kurang}<p>{view.kurang} pertanyaan wajib belum dijawab.</p>{/if}
					<ul class="grid list-disc gap-1 pl-5">
						{#each problems as p (p.kunci)}
							<li>
								{#if p.blok !== null}
									<button type="button" class="link text-left" onclick={() => open(p.blok ?? 0, p.baris)}>{p.label_baris ? `${p.label_baris}: ` : ''}{p.teks}</button>
								{:else}{p.teks}{/if}
								{#if p.tingkat !== 'galat'}(perlu alasan){/if}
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
