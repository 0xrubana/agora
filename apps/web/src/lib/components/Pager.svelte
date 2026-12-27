<script lang="ts">
	import { page } from '$app/state';
	let { total, size, what }: { total: number; size: number; what: string } = $props();
	const current = $derived(Math.max(Number(page.url.searchParams.get('hal')) || 1, 1));
	const pages = $derived(Math.max(Math.ceil(total / size), 1));
	const link = (n: number) => {
		const query = new URLSearchParams([...page.url.searchParams]);
		query.set('hal', String(n));
		return `?${query}`;
	};
</script>

<div class="mt-3 flex items-center gap-4">
	<span class="hint">{total.toLocaleString('id-ID')} {what}{pages > 1 ? `, halaman ${current} dari ${pages}` : ''}</span>
	{#if current > 1}<a class="link" href={link(current - 1)}>Sebelumnya</a>{/if}
	{#if current < pages}<a class="link" href={link(current + 1)}>Berikutnya</a>{/if}
</div>
