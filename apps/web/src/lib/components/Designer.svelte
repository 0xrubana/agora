<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { enhance } from '$app/forms';
	import type { Schemas } from '@agora/api-client';
	import { emptyAnswers, Engine, FormFiller, loadEngine, parseForm, writeForm, type Isian, type Laporan, type Mode, type Model, type ModelLengkap, type Uji } from '@agora/form-ui';
	import { scenario } from '#lib/builder.ts';
	import Builder from './builder/Builder.svelte';
	import SourceEditor from './SourceEditor.svelte';

	let {
		detail,
		version,
		error
	}: { detail: Schemas['FormDetail']; version: Schemas['FormVersion']; error?: string } = $props();

	const readonly = $derived(!!version.published_at);
	// svelte-ignore state_referenced_locally -- induk memasang ulang komponen ini saat versi berganti
	let source = $state(version.source);
	// svelte-ignore state_referenced_locally
	let saved = $state(version.source);
	// svelte-ignore state_referenced_locally
	let revision = version.revision;

	let tab = $state<'masalah' | 'pratinjau' | 'uji'>('pratinjau');
	// Versi terbit tidak bisa diubah, jadi dibuka sebagai teks.
	// svelte-ignore state_referenced_locally
	let visual = $state(!version.published_at);
	let loaded = $state(false);
	let mode = $state<Mode>('mandiri');
	let answers = $state<Isian>(emptyAnswers());
	let report = $state.raw<Laporan>();
	// Versi terakhir yang tanpa galat, supaya pratinjau tidak hilang saat sedang mengetik.
	let good = $state.raw<{ engine: Engine; model: Model }>();
	/** Apakah pratinjau sudah sama dengan teks sekarang. */
	let current = $state(true);
	let scenarios = $state.raw<Uji[]>([]);
	let failure = $state('');
	let editor: SourceEditor | undefined = $state();

	const errors = $derived(report?.masalah.filter((m) => m.tingkat === 'galat').length ?? 0);
	const failed = $derived(report?.uji.filter((u) => !u.lulus).length ?? 0);
	const names = $derived((good?.model.variabel ?? []).map((v) => ({ kode: v.kode, label: v.label[good!.model.bahasa] ?? '' })));

	// ---- memeriksa saat mengetik

	function inspect() {
		const engine = new Engine(source, version.previous_source);
		report = engine.report;
		const parsed = parseForm(source);
		if (parsed) scenarios = parsed.uji;
		current = show(engine) || (!!parsed?.uji.length && show(withoutScenarios(parsed)));
	}

	/** Memakai mesin ini untuk pratinjau bila kuesionernya tanpa galat. */
	function show(engine: Engine | undefined): boolean {
		if (!engine?.report.model) {
			engine?.free();
			return false;
		}
		const old = good;
		good = { engine, model: engine.report.model };
		old?.engine.free();
		return true;
	}

	/** Skenario uji yang salah tidak perlu menahan pratinjau. */
	function withoutScenarios(model: ModelLengkap): Engine | undefined {
		try {
			return new Engine(writeForm({ ...model, uji: [] }), version.previous_source);
		} catch {
			return undefined;
		}
	}

	function removeScenario(index: number) {
		const model = parseForm(source);
		const name = model?.uji[index]?.nama;
		if (!model || !confirm(`Hapus skenario uji "${name}"?`)) return;
		if (source.includes('#') && !confirm('Komentar di teks kuesioner akan hilang. Lanjutkan?')) return;
		model.uji.splice(index, 1);
		changed(writeForm(model));
		rewritten++;
	}

	let ready = false;
	let checking: ReturnType<typeof setTimeout>;
	let saving: ReturnType<typeof setTimeout>;

	onMount(() => {
		loadEngine().then(
			() => {
				ready = loaded = true;
				inspect();
			},
			() => (failure = 'Mesin kuesioner tidak bisa dimuat. Muat ulang halaman.')
		);
		return () => {
			clearTimeout(checking);
			clearTimeout(saving);
		};
	});

	async function goTo(m: Laporan['masalah'][number]) {
		visual = false;
		await tick();
		editor?.goTo(m);
	}

	function changed(value: string) {
		source = value;
		clearTimeout(checking);
		checking = setTimeout(() => ready && inspect(), 200);
		clearTimeout(saving);
		saving = setTimeout(save, 1000);
	}

	/** Isian di pratinjau menjadi skenario uji: aturan yang muncul sekarang harus muncul lagi nanti. */
	let rewritten = $state(0);
	function keepScenario() {
		const model = parseForm(source);
		if (!model || !good) return;
		const name = prompt('Nama skenario uji, misalnya "umur 99 meminta alasan"')?.trim();
		if (!name) return;
		const view = good.engine.view(answers, { mode, blok: 0, baris: null });
		model.uji.push(scenario(model, name, $state.snapshot(answers) as Isian, view));
		if (source.includes('#') && !confirm('Komentar di teks kuesioner akan hilang. Lanjutkan?')) return;
		changed(writeForm(model));
		rewritten++;
		tab = 'uji';
	}

	// ---- menyimpan otomatis

	let saveError = $state('');
	let stale = $state(false);
	let running: Promise<void> | undefined;

	/** Selesai setelah teks terakhir tersimpan, atau setelah gagal. */
	const save = () => (running ??= saveAll().finally(() => (running = undefined)));

	async function saveAll() {
		while (source !== saved && !stale) {
			const text = source;
			// Sesi yang berakhir dijawab dengan pengalihan ke halaman masuk; jangan diikuti.
			const response = await fetch(`/kuesioner/${detail.form.id}/simpan`, {
				method: 'PUT',
				redirect: 'manual',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ number: version.number, source: text, revision })
			}).catch(() => null);
			if (!response?.ok) {
				const body = await response?.json().catch(() => null);
				stale = response?.status === 409;
				saveError =
					body?.message ??
					(response?.type === 'opaqueredirect'
						? 'Belum tersimpan: sesi berakhir. Masuk kembali di tab lain, lalu coba lagi.'
						: 'Belum tersimpan: server tidak bisa dihubungi.');
				return;
			}
			revision = (await response.json()).revision;
			saved = text;
			saveError = '';
		}
	}

	const dirty = $derived(source !== saved);
	beforeNavigate((navigation) => {
		if (!dirty) return;
		if (navigation.willUnload) navigation.cancel();
		else if (!confirm('Perubahan terakhir belum tersimpan. Tetap tinggalkan halaman?')) navigation.cancel();
	});
</script>

{#snippet tabButton(id: typeof tab, label: string, count: string, tone: string)}
	<button
		class={['flex min-h-11 items-center gap-2 border-b-3 text-sm', tab === id ? 'border-teal font-semibold' : 'border-transparent text-muted hover:text-ink']}
		aria-pressed={tab === id}
		onclick={() => (tab = id)}
	>
		{label}{#if count}<span class={['badge', tone]}>{count}</span>{/if}
	</button>
{/snippet}

<div class="grid gap-3">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div>
			<h1 class="text-xl">{detail.form.title}</h1>
			<p class="hint">
				{detail.form.code}, versi {version.number}{readonly ? ', sudah terbit.' : ', draf.'}
				{#if !readonly}<span role="status">{saveError ? '' : dirty ? 'Menyimpan…' : 'Tersimpan.'}</span>{/if}
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-3">
			{#if !readonly}
				<div class="flex" role="group" aria-label="Cara menyusun">
					<button class={['btn rounded-r-none', visual && 'btn-on']} aria-pressed={visual} onclick={() => (visual = true)}>Visual</button>
					<button class={['btn -ml-px rounded-l-none', !visual && 'btn-on']} aria-pressed={!visual} onclick={() => (visual = false)}>Teks</button>
				</div>
			{/if}
			{#if detail.versions.length > 1}
				<nav class="flex gap-3 text-sm" aria-label="Versi">
					{#each detail.versions as v (v.number)}
						<a class={v.number === version.number ? 'font-semibold' : 'link'} href="?versi={v.number}" aria-current={v.number === version.number ? 'page' : undefined}>
							Versi {v.number}{v.published_at ? '' : ' (draf)'}
						</a>
					{/each}
				</nav>
			{/if}
			{#if !readonly}
				<form
					method="post"
					action="?/publish"
					{@attach enhance(async ({ formData, cancel }) => {
						if (!confirm(`Terbitkan versi ${version.number}? Versi yang sudah terbit tidak bisa diubah lagi.`)) return cancel();
						clearTimeout(saving);
						await save();
						if (dirty) return cancel();
						formData.set('revision', String(revision));
					})}
				>
					<input type="hidden" name="number" value={version.number} />
					<button class="btn btn-primary" disabled={!report?.siap_terbit}>Terbitkan</button>
				</form>
			{:else if !detail.form.draft}
				<form method="post" action="?/revise" {@attach enhance()}>
					<button class="btn btn-primary">Buat versi baru</button>
				</form>
			{/if}
		</div>
	</div>

	{#if error || failure}<p class="alert alert-danger" role="alert">{error || failure}</p>{/if}
	{#if saveError}
		<div class="alert alert-danger flex flex-wrap items-center gap-3" role="alert">
			{saveError}
			{#if stale}<a class="link" href={`?versi=${version.number}`} data-sveltekit-reload>Muat ulang</a>
			{:else}<button class="btn" onclick={save}>Coba lagi</button>{/if}
		</div>
	{/if}

	<div class="grid gap-3 xl:h-[calc(100dvh-8.5rem)] xl:min-h-[30rem] xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
		<div class="h-[28rem] min-h-0 overflow-hidden rounded-xl border border-line bg-white xl:h-auto">
			{#if visual}
				{#key rewritten}{#if loaded}<Builder {source} onchange={changed} />{:else}<p class="hint p-5">Memuat perancang…</p>{/if}{/key}
			{:else}
				{#key rewritten}<SourceEditor bind:this={editor} value={source} {readonly} problems={report?.masalah ?? []} {names} onchange={changed} />{/key}
			{/if}
		</div>
		<div class="flex min-h-0 flex-col overflow-hidden rounded-xl border border-line bg-white">
			<div class="flex gap-6 border-b border-line px-5">
				{@render tabButton('pratinjau', 'Pratinjau', '', '')}
				{@render tabButton('masalah', 'Masalah', report?.masalah.length ? String(report.masalah.length) : '', errors ? 'badge-danger' : 'badge-notice')}
				{@render tabButton('uji', 'Uji', failed ? `${failed} gagal` : report?.uji.length ? `${report.uji.length} lulus` : '', failed ? 'badge-danger' : 'badge-ok')}
			</div>
			<div class="min-h-0 flex-1 overflow-y-auto p-5">
				{#if !report}
					<p class="hint">Memuat mesin kuesioner…</p>
				{:else if tab === 'masalah'}
					{#if report.masalah.length}
						<ul class="grid gap-1">
							{#each report.masalah as m, i (i)}
								<li>
									<button class="w-full rounded-lg p-2 text-left text-sm hover:bg-blush" onclick={() => goTo(m)}>
										<span class={['badge mr-1', m.tingkat === 'galat' ? 'badge-danger' : 'badge-notice']}>{m.tingkat === 'galat' ? 'Galat' : 'Peringatan'}</span>
										Baris {m.baris}: {m.pesan}
									</button>
								</li>
							{/each}
						</ul>
					{:else}
						<p>Tidak ada masalah.</p>
					{/if}
				{:else if tab === 'uji'}
					{#if errors}<p class="alert mb-4">Skenario dijalankan setelah semua galat diperbaiki. Skenario yang tidak terpakai lagi bisa dihapus.</p>{/if}
					{#if scenarios.length}
						<ul class="grid gap-3 text-sm">
							{#each scenarios as s, i (i)}
								{const u = $derived(errors ? undefined : report.uji[i])}
								<li class="flex items-start justify-between gap-3">
									<div>
										{#if u}<span class={['badge mr-1', u.lulus ? 'badge-ok' : 'badge-danger']}>{u.lulus ? 'Lulus' : 'Gagal'}</span>{/if}
										{s.nama}
										{#each u?.masalah ?? [] as text, n (n)}<p class="hint mt-1">{text}</p>{/each}
									</div>
									{#if !readonly}<button type="button" class="link shrink-0 text-danger" aria-label={`Hapus skenario ${s.nama}`} onclick={() => removeScenario(i)}>Hapus</button>{/if}
								</li>
							{/each}
						</ul>
					{:else}
						<p>Belum ada skenario uji. Isi pratinjau, lalu pilih Jadikan skenario uji.</p>
					{/if}
				{:else}
					{#if errors && !current}
						<p class="alert mb-4">
							{good ? 'Pratinjau belum mengikuti perubahan terakhir, karena kuesioner masih punya galat.' : 'Pratinjau muncul setelah semua galat diperbaiki.'}
							<button type="button" class="link" onclick={() => (tab = 'masalah')}>Lihat {errors} masalah</button>
						</p>
					{/if}
					{#if good}
						<div class="mb-5 flex flex-wrap items-center justify-between gap-3">
							<label class="flex items-center gap-2 text-sm whitespace-nowrap">
								Teks untuk
								<select class="input" bind:value={mode}>
									<option value="mandiri">responden</option>
									<option value="wawancara">petugas</option>
								</select>
							</label>
							<div class="flex flex-wrap gap-2">
								{#if !readonly}<button class="btn" onclick={keepScenario}>Jadikan skenario uji</button>{/if}
								<button class="btn" onclick={() => (answers = emptyAnswers())}>Kosongkan isian</button>
							</div>
						</div>
						<FormFiller engine={good.engine} model={good.model} bind:answers {mode} />
					{/if}
				{/if}
			</div>
		</div>
	</div>
</div>
