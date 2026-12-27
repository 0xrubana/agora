<script lang="ts">
	import { enhance } from '$app/forms';

	/** Satu tindakan tanpa isian. `ask` meminta kepastian untuk yang tidak bisa dibatalkan. */
	let {
		label,
		action,
		fields = {},
		ask,
		kind = 'btn',
		disabled = false
	}: { label: string; action: string; fields?: Record<string, string>; ask?: string; kind?: string; disabled?: boolean } = $props();
	let busy = $state(false);
</script>

<form
	method="post"
	{action}
	class="inline"
	{@attach enhance(({ cancel }) => {
		if (ask && !confirm(ask)) return cancel();
		busy = true;
		return async ({ update }) => {
			await update();
			busy = false;
		};
	})}
>
	{#each Object.entries(fields) as [name, value] (name)}<input type="hidden" {name} {value} />{/each}
	<button class={kind} disabled={disabled || busy}>{label}</button>
</form>
