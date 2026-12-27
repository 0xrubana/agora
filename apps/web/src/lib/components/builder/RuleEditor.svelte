<script lang="ts">
	import type { FullBlock, FullModel, Rule } from '@agora/form-ui';
	import Field from '#lib/components/Field.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { defaultCondition } from '#lib/builder.ts';
	import ConditionField from './ConditionField.svelte';

	/** `rules` is the part of `model.rules` shown in this block. */
	let { model, block, rules, edit }: { model: FullModel; block: FullBlock; rules: Rule[]; edit: (change: () => void) => void } = $props();
	const asked = $derived(block.questions.flatMap((q) => model.variables.find((v) => v.code === q.variable && !v.formula) ?? []));
	const lang = $derived(model.language);
	let open = $state<string | null>(null);
	const LEVEL = [
		{ id: 'galat', name: 'Galat: harus diperbaiki' },
		{ id: 'peringatan', name: 'Peringatan: perlu dipastikan' },
		{ id: 'info', name: 'Info' }
	];
	const TIME = [
		{ id: 'mengisi', name: 'Saat mengisi' },
		{ id: 'kirim', name: 'Saat dikirim' },
		{ id: 'server', name: 'Di server, dibandingkan dengan dokumen lain' }
	];
	const TONE = { galat: 'badge-danger', peringatan: 'badge-notice', info: 'badge-info' };
	const reachable = (roster?: string) => model.variables.filter((v) => !v.roster || v.roster === roster);

	function add() {
		let n = model.rules.length + 1;
		const next = () => `R${String(n).padStart(2, '0')}`;
		while (model.rules.some((r) => r.code === next())) n++;
		const code = next();
		const first = asked.at(-1);
		if (!first) return;
		edit(() => model.rules.push({ code, level: 'galat', when: 'mengisi', condition: defaultCondition(model, first), anchor: first.code, ask_reason: false, message: { [lang]: 'Tulis pesan untuk pengisi' }, ...(first.roster && { roster: first.roster }) }));
		open = code;
	}
	function target(rule: Rule, code: string) {
		const [before, after] = [rule.anchor, code].map((c) => model.variables.find((v) => v.code === c));
		if (!after) return;
		edit(() => {
			if (before && rule.condition === defaultCondition(model, before)) rule.condition = defaultCondition(model, after);
			rule.anchor = code;
			if (after.roster) rule.roster = after.roster;
		});
	}
	function scope(rule: Rule, roster: string) {
		edit(() => {
			rule.roster = roster || undefined;
			if (!reachable(rule.roster).some((v) => v.code === rule.anchor)) rule.anchor = reachable(rule.roster)[0]?.code ?? '';
		});
	}
</script>

<p class="hint mb-3 max-w-prose">Setiap rule menandai jawaban yang salah atau janggal, misalnya umur lebih dari 120.</p>
<ul class="grid gap-2">
	{#each rules as r (r.code)}
		<li class="rounded-xl border border-line bg-white">
			<button type="button" class="flex w-full items-start justify-between gap-3 p-4 text-left" aria-expanded={open === r.code} onclick={() => (open = open === r.code ? null : r.code)}>
				<span><strong>{r.name ?? r.message[lang]}</strong><br /><span class="hint">{r.code}, bila {r.condition}</span></span><span class={['badge', TONE[r.level]]}>{r.level}</span>
			</button>
			{#if open === r.code}
				<div class="grid gap-5 border-t border-line p-4">
					<SelectField label="Pertanyaan yang diperiksa" value={r.anchor} options={[...new Set([r.anchor, ...asked.map((v) => v.code)])].map((code) => ({ id: code, name: model.variables.find((v) => v.code === code)?.label[lang] || code }))} onchange={(e) => target(r, e.currentTarget.value)} />
					<ConditionField {model} variables={reachable(r.roster)} label="Ditandai bila" value={r.condition} onchange={(v) => v && edit(() => (r.condition = v))} />
					<Field label="Pesan untuk pengisi" value={r.message[lang] ?? ''} oninput={(e) => edit(() => (r.message[lang] = e.currentTarget.value))} />
					<div class="grid gap-5 sm:grid-cols-2">
						<SelectField label="Tingkat" value={r.level} options={LEVEL} onchange={(e) => edit(() => (r.level = e.currentTarget.value as Rule['level']))} />
						<SelectField label="Diperiksa" value={r.when} options={TIME} onchange={(e) => edit(() => (r.when = e.currentTarget.value as Rule['when']))} />
						{#if model.roster.length}<SelectField label="Berlaku untuk" value={r.roster ?? ''} empty="Seluruh dokumen" options={model.roster.map((x) => ({ id: x.code, name: `Setiap ${(x.label[lang] ?? x.code).toLowerCase()}` }))} onchange={(e) => scope(r, e.currentTarget.value)} />{/if}
					</div>
					{#if r.level === 'peringatan'}<label class="choice"><input type="checkbox" checked={r.ask_reason} onchange={(e) => edit(() => (r.ask_reason = e.currentTarget.checked))} />Pengisi harus menulis alasannya</label>{/if}
					<div><button type="button" class="btn btn-danger" onclick={() => confirm(`Hapus rule ${r.code}?`) && edit(() => model.rules.splice(model.rules.indexOf(r), 1))}>Hapus rule</button></div>
				</div>
			{/if}
		</li>
	{/each}
</ul>
<button type="button" class="btn mt-2 w-full border-dashed" onclick={add} disabled={!asked.length}>Tambah rule</button>
