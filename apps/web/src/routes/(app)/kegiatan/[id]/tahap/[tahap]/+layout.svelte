<script lang="ts">
	import { page } from '$app/state';
	import Alert from '#lib/components/Alert.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import Tabs from '#lib/components/Tabs.svelte';
	import { date } from '#lib/format.ts';
	import type { Role } from '#lib/roles.ts';
	let { data, children } = $props();
	const root = $derived(`/kegiatan/${data.campaign.id}/tahap/${data.stage.id}`);
	const has = (...roles: Role[]) => roles.some((r) => data.me.roles.includes(r));
	const tabs = $derived(
		[
			{ show: true, href: root, label: 'Kemajuan' },
			{ show: has('manajer_kegiatan', 'pengawas'), href: `${root}/tugas`, label: 'Pembagian tugas' },
			{ show: has('manajer_kegiatan'), href: `${root}/undangan`, label: 'Pengisian mandiri' },
			{ show: has('manajer_kegiatan', 'pengawas'), href: `${root}/periksa`, label: 'Pemeriksaan' },
			{ show: has('manajer_kegiatan', 'pengawas'), href: `${root}/mutu`, label: 'Mutu' }
		].filter((t) => t.show)
	);
	const message = $derived(page.form as { ok?: string; error?: string } | null);
</script>

<PageHead title={data.stage.name} note={`${date(data.stage.starts_on)} sampai ${date(data.stage.ends_on)}`} back={{ href: `/kegiatan/${data.campaign.id}`, label: data.campaign.name }} />
{#if data.campaign.status !== 'berjalan'}<p class="alert mb-5">{data.campaign.status === 'persiapan' ? 'Kegiatan belum dimulai. Petugas dan responden belum bisa mengisi.' : 'Kegiatan sudah ditutup. Data hanya bisa dilihat dan diekspor.'}</p>{/if}
{#if data.stage.kind === 'pendataan'}<Tabs items={tabs} label="Bagian tahap" />{/if}
<Alert ok={message?.ok} error={message?.error} />
{@render children()}
