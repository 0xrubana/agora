<script lang="ts">
	import { onMount } from 'svelte';
	import { enhance } from '$app/forms';
	import { beforeNavigate, goto, invalidateAll } from '$app/navigation';
	import { Engine, EventQueue, FormFiller, loadEngine, type Answers, type MediaStore, type Model } from '@agora/form-ui';
	import Alert from '#lib/components/Alert.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { dateTime } from '#lib/format.ts';
	import { channel, docStatus, flagKind, outcome } from '#lib/labels.ts';
	import History from './History.svelte';

	let { data, form } = $props();
	const d = $derived(data.detail);
	const root = $derived(`/dokumen/${d.document.id}`);
	const list = $derived(`/kegiatan/${d.document.campaign_id}/tahap/${d.document.stage_id}/periksa`);
	const name = $derived(d.unit?.identity.name || d.unit?.code || 'Isian tanpa unit');
	const reviewing = $derived(d.can_review && ['terkirim', 'disetujui'].includes(d.document.status));
	const open = $derived(d.notes.filter((n) => !n.resolved));

	let engine = $state.raw<Engine>();
	let model = $state.raw<Model>();
	let queue = $state.raw<EventQueue>();
	// svelte-ignore state_referenced_locally -- initial answers; later changes belong to this page
	let answers = $state<Answers>(structuredClone(data.detail.answers.answers) as Answers);
	let failure = $state('');
	let sending = $state(false);

	const media: MediaStore = {
		url: (id) => `${root}/media/${id}`,
		save: async (id, file) => {
			const response = await fetch(`${root}/media/${id}`, { method: 'PUT', body: file, headers: { 'Content-Type': file.type }, redirect: 'manual' }).catch(() => null);
			if (response?.ok) return null;
			return (await response?.json().catch(() => null))?.message ?? 'The file was not uploaded. Check your connection, then try again.';
		}
	};

	onMount(() => {
		loadEngine().then(
			() => {
				engine = new Engine(data.detail.answers.source);
				model = engine.report.model ?? undefined;
				if (data.detail.can_edit) {
					queue = new EventQueue(data.detail.document.id, (body) =>
						fetch(`${root}/peristiwa`, { method: 'POST', body, headers: { 'Content-Type': 'application/json' }, redirect: 'manual' })
					);
					answers = queue.restore(answers);
				}
			},
			() => (failure = 'The questionnaire cannot be loaded. Reload the page.')
		);
		return () => {
			queue?.flush();
			queue?.stop();
			engine?.free();
		};
	});
	beforeNavigate((navigation) => {
		if (navigation.willUnload && queue?.pending) navigation.cancel();
	});

	async function submit() {
		sending = true;
		failure = '';
		if (!(await queue?.flush())) failure = queue?.rejected || 'Not submitted because the connection was lost. The answers are safe on this computer; try again later.';
		else {
			const response = await fetch(`${root}/kirim`, { method: 'POST', redirect: 'manual' }).catch(() => null);
			if (response?.ok) return void (await goto('/tugas?terkirim=1', { invalidateAll: true }));
			failure = (await response?.json().catch(() => null))?.message ?? 'The response was not submitted. Try again.';
		}
		sending = false;
	}

	// ---- reviewer notes per question
	let drafts = $state<Record<string, string>>({});
	const notes = $derived(
		Object.entries(drafts)
			.filter(([, text]) => text.trim())
			.map(([key, text]) => {
				const [variable_id, row_key] = key.split('/');
				return { variable_id, row_key: row_key || null, text };
			})
	);
</script>

{#snippet beside(id: string, row: string | null)}
	{#each open.filter((n) => n.variable_id === id && (n.row_key ?? null) === row) as n (n.id)}
		<p class="alert"><strong>Catatan {n.author}:</strong> {n.text}</p>
	{/each}
	{#if reviewing}
		{const key = $derived(`${id}/${row ?? ''}`)}
		{#if drafts[key] !== undefined}
			<label class="grid gap-1 text-sm">Catatan untuk pengisi<textarea class="input" rows="2" bind:value={drafts[key]}></textarea></label>
		{:else}<button type="button" class="link w-fit text-sm" onclick={() => (drafts[key] = '')}>Beri catatan</button>{/if}
	{/if}
{/snippet}

{#snippet decide(decision: string, label: string, kind: string)}
	<form method="post" action="?/review" {@attach enhance(() => ({ update }) => update({ reset: false }))}>
		<input type="hidden" name="decision" value={decision} />
		<input type="hidden" name="notes" value={JSON.stringify(decision === 'dikembalikan' ? notes : [])} />
		<input type="hidden" name="note" value={decision === 'dikembalikan' ? 'Lihat catatan di pertanyaan.' : ''} />
		<input type="hidden" name="back" value={list} />
		<button class={kind}>{label}</button>
	</form>
{/snippet}

<PageHead title={name} note={d.unit ? [d.unit.identity.address, `kode ${d.unit.code}`].filter(Boolean).join(', ') : undefined} back={d.can_edit ? { href: '/tugas', label: 'Tugas saya' } : d.can_review ? { href: list, label: 'Pemeriksaan' } : { href: '/tugas', label: 'Tugas saya' }}>
	{#snippet actions()}
		{#if d.can_edit}
			<FormModal label="Catat kunjungan" action="?/visit" submit="Simpan kunjungan" note="Dipakai bila wawancara belum bisa dilakukan.">
				<SelectField label="Hasil" name="outcome" required value="tidak_ditemukan" options={Object.entries(outcome).map(([id, e]) => ({ id, name: e.label }))} />
				<Field label="Keterangan" name="note" placeholder="Janji hari Sabtu pukul 10" />
				<label class="choice"><input type="checkbox" name="close" />Tutup sebagai tanpa respons, tidak akan dikunjungi lagi</label>
			</FormModal>
		{:else if d.document.status === 'tanpa_respons'}
			{#if d.can_review}<FormModal label="Tugaskan lagi" action="?/reopen" submit="Tugaskan lagi"><Field label="Alasan" name="reason" required /></FormModal>{/if}
			<FormModal label="Ajukan pengganti" title="Ajukan unit pengganti" action="?/replace" submit="Ajukan" note="Pengganti diambil dari cadangan pada strata yang sama."><Field label="Alasan" name="reason" required /></FormModal>
		{:else if d.document.status === 'final' && d.can_reopen}
			<FormModal label="Buka kembali" title="Buka kembali dokumen final" action="?/review" submit="Buka kembali">
				<input type="hidden" name="decision" value="dikembalikan" />
				<Field label="Alasan" name="note" required />
			</FormModal>
		{/if}
	{/snippet}
</PageHead>
<Alert ok={form?.ok} error={form?.error || failure || queue?.rejected} />

<div class="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_18rem]">
	<div class="min-w-0">
		{#if engine && model}
			<div class="card">
				<FormFiller {engine} {model} bind:answers mode={d.document.channel === 'petugas' ? 'wawancara' : 'mandiri'} readonly={!d.can_edit || !!queue?.rejected} onchange={(c) => queue?.add(c)} onsubmit={submit} busy={sending} {media} extra={beside} />
			</div>
		{:else if !failure}<p class="hint" role="status">Memuat kuesioner…</p>{/if}
	</div>

	<aside class="grid gap-5 lg:sticky lg:top-6">
		{#if reviewing}
			<section class="card grid gap-3 border-teal">
				<h2>Keputusan</h2>
				{#if d.document.status === 'terkirim'}{@render decide('disetujui', 'Setujui', 'btn btn-primary w-full')}{/if}
				{#if notes.length}{@render decide('dikembalikan', `Kembalikan dengan ${notes.length} catatan`, 'btn w-full')}
				{:else}<p class="hint">Untuk mengembalikan, beri catatan pada pertanyaan yang perlu diperbaiki.</p>{/if}
			</section>
		{/if}
		{#if d.flags.length}
			<section class="card">
				<h2>Tanda mutu</h2>
				<ul class="mt-2 grid gap-3 text-sm">
					{#each d.flags as f (f.id)}<li class={['border-l-4 pl-3', f.closed ? 'border-line text-muted' : 'border-amber']}><strong>{flagKind[f.kind].label}</strong>{f.closed ? ' (sudah diperiksa)' : ''}<br />{f.detail}</li>{/each}
				</ul>
			</section>
		{/if}
		<section class="card">
			<div class="flex items-center justify-between gap-2"><h2>Status</h2><Badge of={docStatus[d.document.status]} /></div>
			{#if d.can_edit}
				<p class="hint mt-2" role="status">{queue?.offline ? 'Sambungan terputus. Jawaban dikirim begitu tersambung lagi.' : queue?.pending ? 'Menyimpan…' : 'Semua jawaban tersimpan.'}</p>
			{/if}
			<p class="mt-2 text-sm">{d.holder_name ?? channel[d.document.channel].label}</p>
			{#if d.changes.length || d.visits.length}
				<ol class="mt-3 grid gap-3 border-t border-line pt-3 text-sm">
					{#each d.changes as c (c.at + c.to_status)}<li><strong>{docStatus[c.to_status].label}</strong><br /><span class="hint">{dateTime(c.at)}{c.reason ? `. ${c.reason}` : ''}</span></li>{/each}
					{#each d.visits as v (v.at)}<li><strong>Kunjungan: {outcome[v.outcome].label.toLowerCase()}</strong><br /><span class="hint">{dateTime(v.at)}{v.note ? `. ${v.note}` : ''}</span></li>{/each}
				</ol>
			{/if}
		</section>
		{#if d.can_review && model}<History url={`${root}/peristiwa`} {model} />{/if}
	</aside>
</div>
<svelte:window ononline={() => queue?.flush().then((ok) => void (ok && invalidateAll()))} />
