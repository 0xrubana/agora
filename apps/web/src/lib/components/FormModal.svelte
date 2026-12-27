<script lang="ts">
	import type { Snippet } from 'svelte';
	import { enhance } from '$app/forms';
	import X from '@lucide/svelte/icons/x';

	/** Tombol yang membuka formulir. Galat tampil di dalamnya; setelah berhasil, tertutup sendiri. */
	let {
		label,
		title = label,
		note,
		action,
		submit,
		kind = 'btn',
		disabled = false,
		children
	}: {
		label: string;
		title?: string;
		note?: string;
		action: string;
		submit: string;
		kind?: string;
		disabled?: boolean;
		children?: Snippet;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let error = $state('');
	let busy = $state(false);
	let open = $state(false);
	const uid = $props.id();
</script>

<button
	type="button"
	class={kind}
	{disabled}
	onclick={() => {
		error = '';
		open = true;
		dialog?.showModal();
	}}>{label}</button
>
<dialog
	bind:this={dialog}
	aria-labelledby={uid}
	class="m-auto max-h-[calc(100dvh-2rem)] w-[min(36rem,calc(100vw-2rem))] overflow-y-auto rounded-xl border border-line bg-white p-5 text-left text-base font-normal whitespace-normal text-ink backdrop:bg-navy/50 sm:p-6"
	onclose={() => (open = false)}
>
	<div class="mb-4 flex items-start justify-between gap-4">
		<h2 id={uid}>{title}</h2>
		<button type="button" class="-m-2 grid size-10 shrink-0 place-items-center rounded-lg hover:bg-blush" aria-label="Tutup" onclick={() => dialog?.close()}><X size={20} /></button>
	</div>
	{#if note}<p class="mb-4 text-muted">{note}</p>{/if}
	{#if error}<p class="alert alert-danger mb-4" role="alert">{error}</p>{/if}
	{#if open}
		<form
			method="post"
			{action}
			enctype="multipart/form-data"
			class="grid gap-5"
			{@attach enhance(() => {
				busy = true;
				error = '';
				return async ({ result, update }) => {
					busy = false;
					if (result.type === 'failure') error = String(result.data?.error ?? 'Permintaan tidak bisa diproses.');
					else if (result.type === 'error') error = 'Server tidak bisa dihubungi. Coba lagi.';
					else {
						dialog?.close();
						await update();
					}
				};
			})}
		>
			{@render children?.()}
			<div class="flex justify-end gap-2">
				<button type="button" class="btn" onclick={() => dialog?.close()}>Batal</button>
				<button class="btn btn-primary" disabled={busy}>{busy ? 'Memproses…' : submit}</button>
			</div>
		</form>
	{/if}
</dialog>
