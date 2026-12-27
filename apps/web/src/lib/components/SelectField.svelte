<script lang="ts">
	import type { HTMLSelectAttributes } from 'svelte/elements';
	import Field from './Field.svelte';
	let {
		label,
		hint,
		options,
		empty,
		value = $bindable(''),
		...rest
	}: { label: string; hint?: string; options: { id: string; name: string }[]; empty?: string; value?: string } & HTMLSelectAttributes = $props();
</script>

<Field {label} {hint}>
	{#snippet control(id)}
		<select {id} class="input" bind:value {...rest}>
			{#if empty !== undefined}<option value="">{empty}</option>{/if}
			{#each options as o (o.id)}<option value={o.id}>{o.name}</option>{/each}
		</select>
	{/snippet}
</Field>
