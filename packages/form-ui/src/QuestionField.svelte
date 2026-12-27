<script lang="ts">
	import type { Snippet } from 'svelte';
	import MediaField from './MediaField.svelte';
	import NumberInput from './NumberInput.svelte';
	import type { Answer, MediaStore, Model, VisibleQuestion, Message, Variable } from './types.ts';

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
		question: VisibleQuestion;
		variable: Variable;
		answer: Answer | undefined;
		messages: Message[];
		reasons: Record<string, string>;
		uid: string;
		onanswer: (answer: Answer | undefined) => void;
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

	const value = $derived(answer && 'value' in answer ? answer.value : null);
	const status = $derived(answer && 'status' in answer ? answer.status : null);
	const choices = $derived(model.code_lists.find((l) => l.code === variable.code_list)?.options ?? []);
	const many = $derived(variable.data_type === 'pilihan' || variable.data_type === 'pilihan_ganda');
	const picked = $derived(Array.isArray(value) ? (value as number[]) : []);
	const place = $derived(value as { latitude: number; longitude: number; accuracy: number } | null);
	let locating = $state('');
	const n = (value: number) => value.toLocaleString('id-ID', { maximumFractionDigits: 15 });
	const range = $derived(
		variable.min !== undefined && variable.max !== undefined
			? `${n(variable.min)} sampai ${n(variable.max)}`
			: variable.min !== undefined
				? `Paling sedikit ${n(variable.min)}`
				: variable.max !== undefined
					? `Paling banyak ${n(variable.max)}`
					: ''
	);

	const statusLabel = (code: string) =>
		BUILTIN[code] ?? model.status.find((s) => s.code === code)?.label[model.language] ?? code;
	const set = (next: unknown) => onanswer(next === null || next === '' ? undefined : { value: next });
	const toggle = (code: number, on: boolean) => {
		const next = choices.map((c) => c.code).filter((c) => (c === code ? on : picked.includes(c)));
		set(next.length ? next : null);
	};

	function locate() {
		locating = 'Mencari lokasi…';
		navigator.geolocation.getCurrentPosition(
			({ coords }) => {
				locating = '';
				set({ latitude: coords.latitude, longitude: coords.longitude, accuracy: Math.round(coords.accuracy) });
			},
			() => (locating = 'Lokasi tidak bisa diambil. Periksa izin lokasi di browser.'),
			{ enableHighAccuracy: true, timeout: 20_000 }
		);
	}
</script>

{#snippet caption()}
	{question.text}{#if !question.required}<span class="font-normal text-muted"> (boleh kosong)</span>{/if}
{/snippet}

<div class="grid gap-2">
	<!-- Extra content stays usable while the answers are locked. -->
	<fieldset disabled={readonly} class="grid min-w-0 gap-2">
	{#if many}
		<fieldset>
			<legend class="font-semibold">{@render caption()}</legend>
			{#each choices as choice (choice.code)}
				<label class="choice">
					{#if variable.data_type === 'pilihan'}
						<input type="radio" name={uid} checked={value === choice.code} onchange={() => set(choice.code)} />
					{:else}
						<input
							type="checkbox"
							checked={picked.includes(choice.code)}
							onchange={(e) => toggle(choice.code, e.currentTarget.checked)}
						/>
					{/if}
					{choice.label[model.language]}
				</label>
			{/each}
		</fieldset>
	{:else}
		<label class="font-semibold" for={uid}>{@render caption()}</label>
		{#if variable.data_type === 'bulat' || variable.data_type === 'desimal'}
			<div class="flex max-w-56 items-center gap-3">
				<NumberInput id={uid} {value} decimal={variable.data_type === 'desimal'} onchange={set} />
				{#if variable.unit}<span>{variable.unit}</span>{/if}
			</div>
			{#if range}<p class="hint">{range}</p>{/if}
		{:else if variable.data_type === 'tanggal'}
			<input id={uid} type="date" class="input" value={value ?? ''} onchange={(e) => set(e.currentTarget.value)} />
		{:else if variable.data_type === 'rujukan'}
			<select id={uid} class="input" value={value ?? ''} onchange={(e) => set(e.currentTarget.value)}>
				<option value="">Pilih…</option>
				{#each question.options ?? [] as option (option.key)}
					<option value={option.key}>{option.label}</option>
				{/each}
			</select>
		{:else if variable.data_type === 'lokasi'}
			<div class="flex flex-wrap items-center gap-x-5 gap-y-1">
				<button id={uid} type="button" class="btn" onclick={locate}>{place ? 'Ambil ulang lokasi' : 'Ambil lokasi'}</button>
				{#if place}<span>{place.latitude.toFixed(5)}, {place.longitude.toFixed(5)} (akurasi {place.accuracy} m)</span>{/if}
			</div>
			{#if locating}<p class="hint" role="status">{locating}</p>{/if}
		{:else if variable.data_type === 'teks'}
			<input id={uid} class="input" autocomplete="off" maxlength={variable.width} value={value ?? ''} oninput={(e) => set(e.currentTarget.value)} />
		{:else}
			<MediaField {uid} kind={variable.data_type} value={value as { id: string; mime: string } | null} {media} onchange={set} />
		{/if}
	{/if}

	{#if variable.special_statuses?.length}
		<div class="flex flex-wrap items-center gap-x-5 gap-y-1">
			{#each variable.special_statuses as code (code)}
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

	{#each messages as message (message.key)}
		<div class={['alert', message.level === 'galat' && 'alert-danger']}>
			{message.text}
			{#if message.ask_reason}
				<label class="mt-2 grid gap-1 text-ink">
					Tulis alasannya
					<input class="input" value={reasons[message.key] ?? ''} oninput={(e) => onreason(message.key, e.currentTarget.value)} />
				</label>
			{/if}
		</div>
	{/each}
	</fieldset>

	{#if variable.concept}
		<details>
			<summary class="text-sm font-semibold text-teal">Penjelasan</summary>
			<p class="hint mt-1 max-w-prose">{variable.concept[model.language]}</p>
		</details>
	{/if}
	{@render extra?.(question.id, rowKey)}
</div>
