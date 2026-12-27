<script lang="ts">
	import type { Snippet } from 'svelte';
	let { title, children }: { title: string; children?: Snippet } = $props();
</script>

<div class="rounded-xl border border-dashed border-control/50 bg-white/60 px-6 py-10 text-center">
	<p class="font-semibold">{title}</p>
	{#if children}<div class="mx-auto mt-1 max-w-prose text-muted">{@render children()}</div>{/if}
</div>
