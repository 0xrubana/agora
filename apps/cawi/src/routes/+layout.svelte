<script lang="ts">
	import '../app.css';
	let { children } = $props();
</script>

<div class="flex min-h-dvh flex-col">
	<header class="bg-navy px-4 text-white print:hidden"><div class="mx-auto flex h-14 max-w-2xl items-center"><a class="text-lg font-extrabold tracking-tight focus-visible:outline-amber" href="/">AGORA</a></div></header>
	<main class="mx-auto w-full max-w-2xl flex-1 px-4 py-6 sm:py-10">{@render children()}</main>
	<footer class="mx-auto w-full max-w-2xl px-4 pb-8 text-sm text-muted print:hidden">Jawaban Anda hanya dipakai untuk kegiatan statistik ini. Identitas Anda disimpan terenkripsi.</footer>
</div>
