<script lang="ts">
	import { page } from '$app/state';
</script>

<svelte:head><title>Halaman tidak bisa dibuka</title></svelte:head>
<h1>{page.status === 404 && !page.error?.message ? 'Halaman tidak ditemukan' : (page.error?.message ?? 'Halaman tidak bisa dibuka')}</h1>
<p class="mt-2 text-muted">Periksa kembali tautan di undangan Anda, atau masukkan kode aksesnya.</p>
<a class="btn mt-5" href="/">Masukkan kode akses</a>
