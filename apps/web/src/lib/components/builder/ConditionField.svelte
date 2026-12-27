<script lang="ts">
	import type { ModelLengkap, VariabelLengkap } from '@agora/form-ui';
	import { isChoice, isNumber } from '#lib/builder.ts';

	/** Satu perbandingan lewat pilihan, atau rumus bebas untuk yang lebih rumit. */
	let {
		model,
		variables,
		value,
		label,
		optional = false,
		onchange
	}: { model: ModelLengkap; variables: VariabelLengkap[]; value: string; label: string; optional?: boolean; onchange: (value: string) => void } = $props();
	const uid = $props.id();
	const OPS = [
		{ id: '=', name: 'sama dengan' },
		{ id: '!=', name: 'bukan' },
		{ id: '<', name: 'kurang dari' },
		{ id: '<=', name: 'paling banyak' },
		{ id: '>', name: 'lebih dari' },
		{ id: '>=', name: 'paling sedikit' }
	];
	const usable = $derived(variables.filter((v) => v.tipe === 'pilihan' || isNumber(v.tipe)));
	const simple = $derived(/^([A-Za-z_]\w*) (=|!=|<|<=|>|>=) (-?\d+(?:\.\d+)?)$/.exec(value));
	const variable = $derived(usable.find((v) => v.kode === simple?.[1]));
	let free = $state(false);
	const mode = $derived(free ? 'rumus' : !value ? 'selalu' : variable ? 'satu' : 'rumus');
	const choices = $derived(isChoice(variable?.tipe ?? 'teks') ? (model.daftar_kode.find((l) => l.kode === variable?.daftar_kode)?.pilihan ?? []) : []);

	function start(kode: string) {
		const v = usable.find((x) => x.kode === kode);
		const first = v?.tipe === 'pilihan' ? model.daftar_kode.find((l) => l.kode === v.daftar_kode)?.pilihan[0]?.kode : 0;
		onchange(`${kode} ${v?.tipe === 'pilihan' ? '=' : '>='} ${first ?? 0}`);
	}
	function pick(next: string) {
		free = next === 'rumus';
		if (next === 'selalu') onchange('');
		else if (next === 'satu' && usable[0]) start(usable[0].kode);
	}
	const t = (text: Record<string, string>) => text[model.bahasa] ?? '';
</script>

<fieldset class="grid gap-2">
	<legend class="label mb-1.5">{label}</legend>
	<select class="input" aria-label={`${label}: cara`} value={mode} onchange={(e) => pick(e.currentTarget.value)}>
		{#if optional || mode === 'selalu'}<option value="selalu">{optional ? 'Selalu' : 'Belum diatur'}</option>{/if}
		{#if usable.length}<option value="satu">Bila jawaban tertentu</option>{/if}
		<option value="rumus">Rumus</option>
	</select>
	{#if mode === 'satu' && variable && simple}
		<div class="grid gap-2 sm:grid-cols-[2fr_auto_1fr]">
			<select class="input" aria-label="Pertanyaan" value={variable.kode} onchange={(e) => start(e.currentTarget.value)}>
				{#each usable as v (v.kode)}<option value={v.kode}>{t(v.label) || v.kode}</option>{/each}
			</select>
			<select class="input" aria-label="Perbandingan" value={simple[2]} onchange={(e) => onchange(`${variable.kode} ${e.currentTarget.value} ${simple[3]}`)}>
				{#each choices.length ? OPS.slice(0, 2) : OPS as o (o.id)}<option value={o.id}>{o.name}</option>{/each}
			</select>
			{#if choices.length}
				<select class="input" aria-label="Jawaban" value={simple[3]} onchange={(e) => onchange(`${variable.kode} ${simple[2]} ${e.currentTarget.value}`)}>
					{#each choices as c (c.kode)}<option value={String(c.kode)}>{t(c.label)}</option>{/each}
				</select>
			{:else}
				<input class="input" aria-label="Nilai" inputmode="decimal" value={simple[3]} onchange={(e) => /^-?\d+(\.\d+)?$/.test(e.currentTarget.value) && onchange(`${variable.kode} ${simple[2]} ${e.currentTarget.value}`)} />
			{/if}
		</div>
	{:else if mode === 'rumus'}
		<input class="input font-mono text-sm" aria-label="Rumus" spellcheck="false" {value} aria-describedby="{uid}-h" onchange={(e) => onchange(e.currentTarget.value.trim())} />
		<p class="hint" id="{uid}-h">Contoh: umur &gt;= 10 dan bekerja = 1. Variabel: {variables.map((v) => v.kode).join(', ')}</p>
	{/if}
</fieldset>
