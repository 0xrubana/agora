<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import type { Answer, Model, Change } from '@agora/form-ui';
	import { dateTime } from '#lib/format.ts';

	/** History of answer changes. Loaded on request, because opening it is recorded. */
	let { url, model }: { url: string; model: Model } = $props();
	let items = $state.raw<Schemas['HistoryItem'][]>();
	let problem = $state('');
	const WHO = { petugas: 'Petugas', responden: 'Responden', pengawas: 'Pengawas' };
	const t = (text: Record<string, string> | undefined) => text?.[model.language] ?? '';

	async function load() {
		const response = await fetch(url, { redirect: 'manual' }).catch(() => null);
		if (response?.ok) items = await response.json();
		else problem = 'The history cannot be loaded.';
	}
	function say(id: string, answer: Answer | null): string {
		if (!answer) return 'dikosongkan';
		if ('status' in answer) return answer.status.replaceAll('_', ' ');
		const variable = model.variables.find((v) => v.id === id);
		const codes = model.code_lists.find((l) => l.code === variable?.code_list)?.options;
		if (codes) return [answer.value].flat().map((c) => t(codes.find((p) => p.code === c)?.label) || String(c)).join(', ');
		return typeof answer.value === 'object' ? 'diisi' : String(answer.value);
	}
	function describe(change: Change): string {
		if (change.kind === 'jawab') return `${t(model.variables.find((v) => v.id === change.variable)?.label)}: ${say(change.variable, change.answer)}`;
		if (change.kind === 'alasan') return `Alasan: ${change.text}`;
		const label = t(model.roster.find((r) => r.id === change.roster)?.label);
		return `${change.kind === 'tambah_baris' ? 'Menambah' : 'Menghapus'} baris ${label.toLowerCase()}`;
	}
</script>

<section class="card">
	<h2>Riwayat jawaban</h2>
	{#if items}
		<ol class="mt-3 grid max-h-96 gap-3 overflow-y-auto text-sm">
			{#each items.toReversed() as e (e.seq)}<li>{describe(e.change as unknown as Change)}<br /><span class="hint">{WHO[e.author_kind]}, {dateTime(e.at)}</span></li>{/each}
		</ol>
	{:else}<button class="link mt-2 text-sm" onclick={load}>Tampilkan riwayat</button>{/if}
	{#if problem}<p class="hint" role="alert">{problem}</p>{/if}
</section>
