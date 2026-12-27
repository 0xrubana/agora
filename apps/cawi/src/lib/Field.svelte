<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';
	let { label, hint, ...input }: { label: string; hint?: string } & HTMLInputAttributes = $props();
	const uid = $props.id();
</script>

<div class="grid gap-1.5">
	<label class="font-semibold" for={uid}>{label}</label>
	<input id={uid} class="input min-h-12" aria-describedby={hint ? `${uid}-h` : undefined} {...input} />
	{#if hint}<p class="hint" id="{uid}-h">{hint}</p>{/if}
</div>
