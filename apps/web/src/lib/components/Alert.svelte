<script lang="ts">
	let { error, ok }: { error?: string | null; ok?: string | null } = $props();
</script>

{#if error}<p class="alert alert-danger mb-4" role="alert">{error}</p>{/if}
{#if ok}<p class="alert alert-ok mb-4" role="status">{ok}</p>{/if}
