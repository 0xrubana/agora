<script lang="ts">
	let { url }: { url: string } = $props();
	let copied = $state(false);
	async function copy() {
		// The clipboard is only available on HTTPS and localhost.
		if (!navigator.clipboard) return void prompt('Salin tautan ini:', url);
		await navigator.clipboard.writeText(url);
		copied = true;
		setTimeout(() => (copied = false), 2000);
	}
</script>

<button type="button" class="link" onclick={copy}>{copied ? 'Tersalin' : 'Salin tautan'}</button>
