<script lang="ts">
	import { page } from '$app/state';
	import Alert from '#lib/components/Alert.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import Tabs from '#lib/components/Tabs.svelte';
	import { date } from '#lib/format.ts';
	import { campaignStatus } from '#lib/labels.ts';
	import type { Role } from '#lib/roles.ts';
	let { data, children } = $props();
	const c = $derived(data.campaign);
	const root = $derived(`/kegiatan/${c.id}`);
	const has = (...roles: Role[]) => roles.some((r) => data.me.roles.includes(r));
	const tabs = $derived(
		[
			{ show: true, href: root, label: 'Tahap' },
			{ show: has('manajer_kegiatan', 'metodolog', 'pengawas'), href: `${root}/unit`, label: 'Daftar unit' },
			{ show: has('manajer_kegiatan', 'pengawas'), href: `${root}/petugas`, label: 'Petugas dan tim' },
			{ show: has('metodolog', 'manajer_kegiatan'), href: `${root}/sampel`, label: 'Sampel' },
			{ show: has('analis', 'manajer_kegiatan', 'metodolog'), href: `${root}/ekspor`, label: 'Ekspor data' },
			{ show: has('manajer_kegiatan'), href: `${root}/atur`, label: 'Pengaturan' }
		].filter((t) => t.show)
	);
	const message = $derived(page.form as { ok?: string; error?: string } | null);
</script>

<PageHead title={c.name} note={`${c.kind === 'sensus' ? 'Sensus' : 'Survei'} ${c.code}, ${date(c.starts_on)} sampai ${date(c.ends_on)}`} back={{ href: '/kegiatan', label: 'Kegiatan' }}>
	{#snippet actions()}
		<Badge of={campaignStatus[c.status]} />
		{#if has('manajer_kegiatan')}
			{#if c.status === 'persiapan'}
				<ActionButton label="Mulai kegiatan" action={`${root}?/status`} fields={{ status: 'berjalan' }} kind="btn btn-primary" ask="Mulai kegiatan? Setelah berjalan, kegiatan tidak bisa kembali ke persiapan." />
			{:else if c.status === 'berjalan'}
				<ActionButton label="Tutup kegiatan" action={`${root}?/status`} fields={{ status: 'ditutup' }} ask="Tutup kegiatan? Petugas dan responden tidak bisa mengisi lagi sampai dibuka kembali." />
			{:else}
				<ActionButton label="Buka kembali" action={`${root}?/status`} fields={{ status: 'berjalan' }} />
			{/if}
		{/if}
	{/snippet}
</PageHead>
<Tabs items={tabs} label="Bagian kegiatan" />
<Alert ok={message?.ok} error={message?.error} />
{@render children()}
