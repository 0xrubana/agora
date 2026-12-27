<script lang="ts">
	let { of }: { of: { label: string; tone?: string } } = $props();
</script>

<span class={['badge', of.tone]}>{of.label}</span>
