<script lang="ts">
	let { name, email, password }: { name: string; email: string; password: string } = $props();
</script>

<div class="alert mb-5 grid gap-2" role="status">
	<p>Kata sandi sementara untuk <strong>{name}</strong> ({email}):</p>
	<p><code class="font-sans text-xl font-bold tracking-wide select-all">{password}</code></p>
	<p class="max-w-prose">
		Catat sekarang, karena tidak akan ditampilkan lagi. Sampaikan langsung kepada pemilik akun. Kata sandi ini wajib diganti
		saat pertama masuk.
	</p>
</div>
