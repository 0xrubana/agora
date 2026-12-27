<script lang="ts">
	import { page } from '$app/state';
	let { items, label }: { items: { href: string; label: string }[]; label: string } = $props();
	// Yang paling panjang menang, supaya halaman anak tidak menandai induknya juga.
	const current = $derived(
		items
			.filter((i) => page.url.pathname === i.href || page.url.pathname.startsWith(`${i.href}/`))
			.sort((a, b) => b.href.length - a.href.length)[0]?.href
	);
</script>

<nav class="-mx-4 mb-6 overflow-x-auto border-b border-line px-4 sm:mx-0 sm:px-0" aria-label={label}>
	<ul class="flex gap-6">
		{#each items as item (item.href)}
			<li>
				<a
					href={item.href}
					aria-current={item.href === current ? 'page' : undefined}
					class={['flex min-h-11 items-center border-b-3 text-sm whitespace-nowrap', item.href === current ? 'border-teal font-semibold' : 'border-transparent text-muted hover:text-ink']}
				>
					{item.label}
				</a>
			</li>
		{/each}
	</ul>
</nav>
