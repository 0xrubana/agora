<script lang="ts">
	import { page } from '$app/state';
	const missing = $derived(page.status === 404);
</script>

<svelte:head><title>{page.status} | AGORA</title></svelte:head>

<main class="mx-auto max-w-xl px-6 py-16">
	<h1>{missing ? 'Halaman tidak ditemukan' : 'Halaman tidak bisa dibuka'}</h1>
	<p class="mt-2 text-muted">{missing ? 'Alamatnya mungkin salah atau datanya sudah dihapus.' : page.error?.message}</p>
	<p class="mt-6"><a class="btn" href="/">Ke beranda</a></p>
</main>
