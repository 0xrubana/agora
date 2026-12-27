<script lang="ts">
	import { onMount } from 'svelte';
	import { beforeNavigate, goto } from '$app/navigation';
	import { Engine, EventQueue, FormFiller, loadEngine, type Answers, type MediaStore, type Model } from '@agora/form-ui';
	let { data } = $props();
	const doc = $derived(data.document);
	const open = $derived(doc.notes.filter((n) => !n.resolved));

	let engine = $state.raw<Engine>();
	let model = $state.raw<Model>();
	let queue = $state.raw<EventQueue>();
	// svelte-ignore state_referenced_locally -- initial answers; later changes belong to this page
	let answers = $state<Answers>(structuredClone(data.document.answers.answers) as Answers);
	let failure = $state('');
	let sending = $state(false);

	const media: MediaStore = {
		url: (id) => `/isi/media/${id}`,
		save: async (id, file) => {
			const response = await fetch(`/isi/media/${id}`, { method: 'PUT', body: file, headers: { 'Content-Type': file.type } }).catch(() => null);
			if (response?.ok) return null;
			return (await response?.json().catch(() => null))?.message ?? 'The file was not uploaded. Check your connection, then try again.';
		}
	};

	onMount(() => {
		loadEngine().then(
			() => {
				engine = new Engine(data.document.answers.source);
				model = engine.report.model ?? undefined;
				if (data.document.can_edit) {
					queue = new EventQueue('responden', (body) => fetch('/isi/peristiwa', { method: 'POST', body, headers: { 'Content-Type': 'application/json' } }));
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
		if (!(await queue?.flush())) failure = queue?.rejected || 'Not submitted because the connection was lost. Your answers are safe on this device; try again shortly.';
		else {
			const response = await fetch('/isi/kirim', { method: 'POST' }).catch(() => null);
			if (response?.ok) return void (await goto('/selesai'));
			failure = (await response?.json().catch(() => null))?.message ?? 'The response was not submitted. Try again.';
		}
		sending = false;
	}
</script>

{#snippet beside(id: string, row: string | null)}
	{#each open.filter((n) => n.variable_id === id && (n.row_key ?? null) === row) as n (n.id)}<p class="alert"><strong>Mohon diperiksa:</strong> {n.text}</p>{/each}
{/snippet}

<svelte:head><title>{doc.campaign}</title></svelte:head>
<svelte:window ononline={() => queue?.flush()} />
<div class="mb-5">
	<h1>{doc.campaign}</h1>
	<p class="hint mt-1" role="status">
		{#if !doc.can_edit}{doc.status === 'ditugaskan' || doc.status === 'dikerjakan' || doc.status === 'dikembalikan' ? 'Isian ini sedang ditutup atau dilanjutkan petugas.' : 'Isian sudah terkirim. Terima kasih.'}
		{:else if queue?.offline}Sambungan terputus. Jawaban dikirim begitu tersambung lagi.
		{:else if queue?.pending}Menyimpan…
		{:else}Semua jawaban tersimpan.{/if}
	</p>
</div>
{#if doc.status === 'dikembalikan'}<p class="alert mb-5">Ada {open.length || 'beberapa'} jawaban yang perlu Anda periksa lagi. Setelah diperbaiki, kirim ulang isiannya.</p>{/if}
{#if failure || queue?.rejected}<p class="alert alert-danger mb-5" role="alert">{failure || queue?.rejected}</p>{/if}
{#if engine && model}
	<FormFiller {engine} {model} bind:answers mode="mandiri" readonly={!doc.can_edit || !!queue?.rejected} onchange={(c) => queue?.add(c)} onsubmit={submit} busy={sending} {media} extra={beside} />
	<form class="mt-8 border-t border-line pt-4" method="post" action="/keluar" onsubmit={(e) => queue?.pending && (e.preventDefault(), queue.flush().then((ok) => ok && (e.target as HTMLFormElement).submit()))}><button class="link text-sm">Berhenti dulu dan keluar dari perangkat ini</button></form>
{:else if !failure}<p class="hint" role="status">Memuat kuesioner…</p>{/if}
