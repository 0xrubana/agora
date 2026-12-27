<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import { num, percent } from '#lib/format.ts';

	/** Kemajuan terhadap target. Garis tegak menandai posisi yang diharapkan hari ini. */
	let { counts, expected, name }: { counts: Schemas['Counts']; expected?: number; name: string } = $props();
	const whole = $derived(Math.max(counts.target, counts.total, 1));
	const parts = $derived(
		[
			{ label: 'disetujui', n: counts.approved, tone: 'bg-chart-done' },
			{ label: 'menunggu diperiksa', n: counts.waiting, tone: 'bg-chart-wait' },
			{ label: 'perlu diperbaiki', n: counts.returned, tone: 'bg-chart-back' },
			{ label: 'tanpa respons', n: counts.nonresponse, tone: 'bg-chart-none' }
		].filter((p) => p.n)
	);
	const said = $derived(`${name}: ${parts.map((p) => `${num(p.n)} ${p.label}`).join(', ') || 'belum ada kiriman'}, dari target ${num(whole)}`);
</script>

<div class="relative h-3 w-full min-w-32" role="img" aria-label={said} title={said}>
	<div class="flex h-full gap-0.5 overflow-hidden rounded bg-navy/8">
		{#each parts as p (p.label)}<div class={['h-full last:rounded-r', p.tone]} style:width={`${(p.n / whole) * 100}%`} title={`${num(p.n)} ${p.label} (${percent(p.n, whole)}%)`}></div>{/each}
	</div>
	{#if expected}<div class="absolute -top-1 -bottom-1 w-0.5 bg-navy" style:left={`${Math.min(expected, 100)}%`}></div>{/if}
</div>
