<script lang="ts">
	import type { Snippet } from 'svelte';
	import MediaField from './MediaField.svelte';
	import NumberInput from './NumberInput.svelte';
	import type { Jawaban, MediaStore, Model, PertanyaanTampil, Pesan, Variabel } from './types.ts';

	let {
		model,
		question,
		variable,
		answer,
		messages,
		reasons,
		uid,
		onanswer,
		onreason,
		rowKey,
		media,
		readonly = false,
		extra
	}: {
		model: Model;
		question: PertanyaanTampil;
		variable: Variabel;
		answer: Jawaban | undefined;
		messages: Pesan[];
		reasons: Record<string, string>;
		uid: string;
		onanswer: (answer: Jawaban | undefined) => void;
		onreason: (key: string, text: string) => void;
		rowKey: string | null;
		media?: MediaStore;
		readonly?: boolean;
		extra?: Snippet<[string, string | null]>;
	} = $props();

	const BUILTIN: Record<string, string> = {
		tidak_tahu: 'Tidak tahu',
		menolak: 'Menolak menjawab',
		tidak_berlaku: 'Tidak berlaku'
	};

	const value = $derived(answer && 'isi' in answer ? answer.isi : null);
	const status = $derived(answer && 'status' in answer ? answer.status : null);
	const choices = $derived(model.daftar_kode.find((l) => l.kode === variable.daftar_kode)?.pilihan ?? []);
	const many = $derived(variable.tipe === 'pilihan' || variable.tipe === 'pilihan_ganda');
	const picked = $derived(Array.isArray(value) ? (value as number[]) : []);
	const place = $derived(value as { lintang: number; bujur: number; akurasi: number } | null);
	let locating = $state('');

	const statusLabel = (code: string) =>
		BUILTIN[code] ?? model.status.find((s) => s.kode === code)?.label[model.bahasa] ?? code;
	const set = (isi: unknown) => onanswer(isi === null || isi === '' ? undefined : { isi });
	const toggle = (code: number, on: boolean) => {
		const next = choices.map((c) => c.kode).filter((c) => (c === code ? on : picked.includes(c)));
		set(next.length ? next : null);
	};

	function locate() {
		locating = 'Mencari lokasi…';
		navigator.geolocation.getCurrentPosition(
			({ coords }) => {
				locating = '';
				set({ lintang: coords.latitude, bujur: coords.longitude, akurasi: Math.round(coords.accuracy) });
			},
			() => (locating = 'Lokasi tidak bisa diambil. Periksa izin lokasi di browser.'),
			{ enableHighAccuracy: true, timeout: 20_000 }
		);
	}
</script>

{#snippet caption()}
	{question.teks}{#if !question.wajib}<span class="font-normal text-muted"> (boleh kosong)</span>{/if}
{/snippet}

<div class="grid gap-2">
	<!-- Tambahan dari luar tetap bisa dipakai saat isiannya terkunci. -->
	<fieldset disabled={readonly} class="grid min-w-0 gap-2">
	{#if many}
		<fieldset>
			<legend class="font-semibold">{@render caption()}</legend>
			{#each choices as choice (choice.kode)}
				<label class="choice">
					{#if variable.tipe === 'pilihan'}
						<input type="radio" name={uid} checked={value === choice.kode} onchange={() => set(choice.kode)} />
					{:else}
						<input
							type="checkbox"
							checked={picked.includes(choice.kode)}
							onchange={(e) => toggle(choice.kode, e.currentTarget.checked)}
						/>
					{/if}
					{choice.label[model.bahasa]}
				</label>
			{/each}
		</fieldset>
	{:else}
		<label class="font-semibold" for={uid}>{@render caption()}</label>
		{#if variable.tipe === 'bulat' || variable.tipe === 'desimal'}
			<div class="flex max-w-56 items-center gap-3">
				<NumberInput id={uid} {value} decimal={variable.tipe === 'desimal'} onchange={set} />
				{#if variable.satuan}<span>{variable.satuan}</span>{/if}
			</div>
		{:else if variable.tipe === 'tanggal'}
			<input id={uid} type="date" class="input" value={value ?? ''} onchange={(e) => set(e.currentTarget.value)} />
		{:else if variable.tipe === 'rujukan'}
			<select id={uid} class="input" value={value ?? ''} onchange={(e) => set(e.currentTarget.value)}>
				<option value="">Pilih…</option>
				{#each question.opsi ?? [] as option (option.kunci)}
					<option value={option.kunci}>{option.label}</option>
				{/each}
			</select>
		{:else if variable.tipe === 'lokasi'}
			<div class="flex flex-wrap items-center gap-x-5 gap-y-1">
				<button id={uid} type="button" class="btn" onclick={locate}>{place ? 'Ambil ulang lokasi' : 'Ambil lokasi'}</button>
				{#if place}<span>{place.lintang.toFixed(5)}, {place.bujur.toFixed(5)} (akurasi {place.akurasi} m)</span>{/if}
			</div>
			{#if locating}<p class="hint" role="status">{locating}</p>{/if}
		{:else if variable.tipe === 'teks'}
			<input id={uid} class="input" autocomplete="off" value={value ?? ''} oninput={(e) => set(e.currentTarget.value)} />
		{:else}
			<MediaField {uid} kind={variable.tipe} value={value as { id: string; mime: string } | null} {media} onchange={set} />
		{/if}
	{/if}

	{#if variable.status_khusus?.length}
		<div class="flex flex-wrap items-center gap-x-5 gap-y-1">
			{#each variable.status_khusus as code (code)}
				<label class="choice">
					<input
						type="checkbox"
						checked={status === code}
						onchange={(e) => onanswer(e.currentTarget.checked ? { status: code } : undefined)}
					/>
					{statusLabel(code)}
				</label>
			{/each}
		</div>
	{/if}

	{#each messages as message (message.kunci)}
		<div class={['alert', message.tingkat === 'galat' && 'alert-danger']}>
			{message.teks}
			{#if message.minta_alasan}
				<label class="mt-2 grid gap-1 text-ink">
					Tulis alasannya
					<input class="input" value={reasons[message.kunci] ?? ''} oninput={(e) => onreason(message.kunci, e.currentTarget.value)} />
				</label>
			{/if}
		</div>
	{/each}
	</fieldset>

	{#if variable.konsep}
		<details>
			<summary class="text-sm font-semibold text-teal">Penjelasan</summary>
			<p class="hint mt-1 max-w-prose">{variable.konsep[model.bahasa]}</p>
		</details>
	{/if}
	{@render extra?.(question.id, rowKey)}
</div>
