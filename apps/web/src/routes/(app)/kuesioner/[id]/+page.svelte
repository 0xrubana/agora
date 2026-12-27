<script lang="ts">
	import Designer from '#lib/components/Designer.svelte';
	let { data, form } = $props();
</script>

<svelte:head><title>{data.detail.form.title} | AGORA</title></svelte:head>

{#key `${data.detail.form.id}/${data.version.number}/${data.version.published_at}`}
	<Designer detail={data.detail} version={data.version} error={form?.error} />
{/key}
