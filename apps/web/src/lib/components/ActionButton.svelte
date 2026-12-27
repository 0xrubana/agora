<script lang="ts">
	import { enhance } from '$app/forms';

	/** One action without input. `ask` requests confirmation for anything that cannot be undone. */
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
