<script lang="ts">
	let { data } = $props();
</script>

<svelte:head><title>Catat kode pribadi</title></svelte:head>
<h1 class="text-3xl">Catat kode ini dulu</h1>
<p class="mt-2 text-muted">Anda memerlukannya untuk melanjutkan isian nanti atau dari perangkat lain. Kode hanya ditampilkan sekali.</p>
<div class="card mt-5 grid gap-5">
	<p class="rounded-lg bg-teal-soft py-6 text-center text-3xl font-extrabold tracking-wider select-all">{data.code}</p>
	<p class="hint">Foto layar ini atau tulis di kertas. Jangan berikan kepada orang lain.</p>
	<form method="post"><button class="btn btn-primary min-h-12 w-full text-base">Sudah saya catat</button></form>
</div>
