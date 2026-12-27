<script lang="ts">
	import type { Snippet } from 'svelte';
	let { title, children }: { title: string; children: Snippet } = $props();
</script>

<svelte:head><title>{title} | AGORA</title></svelte:head>

<div class="grid min-h-dvh lg:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
	<div class="flex flex-col justify-between gap-8 bg-navy px-6 py-6 text-white sm:px-10 lg:py-12">
		<p class="text-xl font-extrabold tracking-tight">AGORA</p>
		<div class="hidden lg:block">
			<p class="max-w-[18ch] text-4xl leading-tight font-bold text-balance">Dari daftar rumah sampai data siap pakai.</p>
			<ol class="mt-10 grid gap-3 text-white/75">
				{#each ['Persiapan', 'Listing', 'Sampling', 'Pendataan', 'Pemeriksaan', 'Ekspor'] as stage, i (stage)}
					<li class="flex items-center gap-3">
						<span class={['size-2.5 rounded-full', i === 3 ? 'bg-amber' : 'bg-teal']}></span>{stage}
					</li>
				{/each}
			</ol>
		</div>
		<p class="hidden text-sm text-white/60 lg:block">Platform data survei dan sensus</p>
	</div>
	<main class="grid content-center px-6 py-10 sm:px-10">
		<div class="mx-auto w-full max-w-md">
			<h1 class="mb-6">{title}</h1>
			{@render children()}
		</div>
	</main>
</div>
