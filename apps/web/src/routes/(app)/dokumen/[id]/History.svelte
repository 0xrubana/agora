<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import type { Jawaban, Model, Perubahan } from '@agora/form-ui';
	import { dateTime } from '#lib/format.ts';

	/** Riwayat perubahan jawaban. Dimuat saat diminta, karena pembukaannya ikut dicatat. */
	let { url, model }: { url: string; model: Model } = $props();
	let items = $state.raw<Schemas['HistoryItem'][]>();
	let problem = $state('');
	const WHO = { petugas: 'Petugas', responden: 'Responden', pengawas: 'Pengawas' };
	const t = (text: Record<string, string> | undefined) => text?.[model.bahasa] ?? '';

	async function load() {
		const response = await fetch(url, { redirect: 'manual' }).catch(() => null);
		if (response?.ok) items = await response.json();
		else problem = 'Riwayat tidak bisa dimuat.';
	}
	function say(id: string, answer: Jawaban | null): string {
		if (!answer) return 'dikosongkan';
		if ('status' in answer) return answer.status.replaceAll('_', ' ');
		const variable = model.variabel.find((v) => v.id === id);
		const codes = model.daftar_kode.find((l) => l.kode === variable?.daftar_kode)?.pilihan;
		if (codes) return [answer.isi].flat().map((c) => t(codes.find((p) => p.kode === c)?.label) || String(c)).join(', ');
		return typeof answer.isi === 'object' ? 'diisi' : String(answer.isi);
	}
	function describe(change: Perubahan): string {
		if (change.jenis === 'jawab') return `${t(model.variabel.find((v) => v.id === change.variabel)?.label)}: ${say(change.variabel, change.jawaban)}`;
		if (change.jenis === 'alasan') return `Alasan: ${change.teks}`;
		const label = t(model.roster.find((r) => r.id === change.roster)?.label);
		return `${change.jenis === 'tambah_baris' ? 'Menambah' : 'Menghapus'} baris ${label.toLowerCase()}`;
	}
</script>

<section class="card">
	<h2>Riwayat jawaban</h2>
	{#if items}
		<ol class="mt-3 grid max-h-96 gap-3 overflow-y-auto text-sm">
			{#each items.toReversed() as e (e.seq)}<li>{describe(e.change as unknown as Perubahan)}<br /><span class="hint">{WHO[e.author_kind]}, {dateTime(e.at)}</span></li>{/each}
		</ol>
	{:else}<button class="link mt-2 text-sm" onclick={load}>Tampilkan riwayat</button>{/if}
	{#if problem}<p class="hint" role="alert">{problem}</p>{/if}
</section>
