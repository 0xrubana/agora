<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLInputAttributes } from 'svelte/elements';

	let {
		label,
		hint,
		control,
		value = $bindable(),
		...input
	}: { label: string; hint?: string; control?: Snippet<[string]> } & HTMLInputAttributes = $props();
	const uid = $props.id();
</script>

<div class="grid content-start gap-1.5">
	<label class="label" for={uid}>{label}</label>
	{#if control}{@render control(uid)}{:else}<input id={uid} class="input" bind:value {...input} />{/if}
	{#if hint}<p class="hint">{hint}</p>{/if}
</div>
