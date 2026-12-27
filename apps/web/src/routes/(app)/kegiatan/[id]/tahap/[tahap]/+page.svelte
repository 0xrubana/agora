<script lang="ts">
	import BlockBoard from './BlockBoard.svelte';
	import Dashboard from './Dashboard.svelte';
	let { data } = $props();
</script>

{#if data.blocks}
	<BlockBoard blocks={data.blocks} crew={data.crew} stage={data.stage.id} />
{:else if data.board}
	<Dashboard board={data.board} path={data.path} region={data.region} root={`/kegiatan/${data.campaign.id}/tahap/${data.stage.id}`} manager={data.me.roles.includes('manajer_kegiatan')} ownTargets={data.targets > 0} />
{/if}
