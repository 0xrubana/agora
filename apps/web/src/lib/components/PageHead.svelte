<script lang="ts">
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import type { Snippet } from 'svelte';

	let {
		title,
		note,
		back,
		actions
	}: { title: string; note?: string; back?: { href: string; label: string }; actions?: Snippet } = $props();
</script>

<svelte:head><title>{title} | AGORA</title></svelte:head>

<div class="mb-6 flex flex-wrap items-end justify-between gap-4">
	<div class="min-w-0">
		{#if back}
			<a class="-ml-1 mb-1 inline-flex min-h-8 items-center gap-1 text-sm font-semibold text-teal hover:text-teal-dark" href={back.href}>
				<ChevronLeft size={16} aria-hidden="true" />{back.label}
			</a>
		{/if}
		<h1>{title}</h1>
		{#if note}<p class="mt-1 max-w-prose text-muted">{note}</p>{/if}
	</div>
	{#if actions}<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>{/if}
</div>
