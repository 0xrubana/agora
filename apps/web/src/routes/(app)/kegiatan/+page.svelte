<script lang="ts">
	import Badge from '#lib/components/Badge.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import { date } from '#lib/format.ts';
	import { campaignStatus } from '#lib/labels.ts';
	let { data } = $props();
	const manager = $derived(data.me.roles.includes('manajer_kegiatan'));
</script>

<PageHead title="Kegiatan" note="Satu kegiatan adalah satu survei atau sensus, dari persiapan sampai ekspor.">
	{#snippet actions()}{#if manager}<a class="btn btn-primary" href="/kegiatan/baru">Buat kegiatan</a>{/if}{/snippet}
</PageHead>
{#if data.campaigns.length}
	<ul class="grid gap-3">
		{#each data.campaigns as c (c.id)}
			<li>
				<a class="card flex flex-wrap items-center justify-between gap-x-6 gap-y-2 transition-colors hover:border-teal" href="/kegiatan/{c.id}">
					<span class="grid"><span class="text-lg font-bold">{c.name}</span><span class="hint">{c.kind === 'sensus' ? 'Sensus' : 'Survei'} {c.code}, {date(c.starts_on)} sampai {date(c.ends_on)}</span></span>
					<Badge of={campaignStatus[c.status]} />
				</a>
			</li>
		{/each}
	</ul>
{:else}
	<Empty title="Belum ada kegiatan">{manager ? 'Buat kegiatan pertama, lalu tambahkan tahap dan daftar unitnya.' : 'Kegiatan yang boleh Anda buka akan muncul di sini.'}</Empty>
{/if}
