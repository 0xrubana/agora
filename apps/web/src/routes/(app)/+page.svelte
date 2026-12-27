<script lang="ts">
	import { page } from '$app/state';
	import Alert from '#lib/components/Alert.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import Progress from '#lib/components/Progress.svelte';
	import { date, num, percent } from '#lib/format.ts';
	import { blockStatus, docStatus } from '#lib/labels.ts';
	import { roleLabel, type Role } from '#lib/roles.ts';
	let { data } = $props();
	const has = (...roles: Role[]) => roles.some((r) => data.me.roles.includes(r));
	const shortcuts = $derived(
		[
			{ show: has('perancang_kuesioner'), href: '/kuesioner', title: 'Kuesioner', text: 'Susun pertanyaan dan aturan pemeriksaannya, uji, lalu terbitkan.' },
			{ show: has('metodolog', 'analis') && !data.work, href: '/kegiatan', title: 'Kegiatan', text: 'Tarik sampel, tinjau penimbang, dan ekspor data.' },
			{ show: has('manajer_kegiatan'), href: '/petugas', title: 'Petugas', text: 'Daftar mitra lapangan, tim, pelatihan, dan surat tugas.' },
			{ show: has('admin_sistem', 'manajer_kegiatan'), href: '/wilayah', title: 'Wilayah', text: 'Kode wilayah, batas, dan blok sensus.' },
			{ show: has('admin_sistem'), href: '/pengguna', title: 'Pengguna', text: 'Buat akun, tentukan peran, dan batasi cakupannya.' }
		].filter((s) => s.show)
	);
</script>

<Alert ok={page.url.searchParams.get('sandi') === 'diganti' ? 'Kata sandi sudah diganti.' : null} />
<PageHead
	title={`Selamat datang, ${data.me.name}`}
	note={data.me.roles.length ? `Peran Anda: ${data.me.roles.map(roleLabel).join(', ')}.` : 'Akun Anda belum punya peran. Hubungi admin sistem.'}
/>

{#if data.tasks || data.blocks.length}
	<section class="mb-10">
		<div class="mb-3 flex items-baseline justify-between"><h2>Kerjakan berikutnya</h2><a class="link text-sm" href="/tugas">Semua tugas</a></div>
		{#if data.tasks?.next.length || data.blocks.length}
			<ul class="overflow-hidden rounded-xl border border-line bg-white">
				{#each data.blocks as b (b.stage_id + b.region_code)}
					<li class="border-line not-first:border-t"><a class="flex items-center justify-between gap-4 px-5 py-3 hover:bg-teal-soft/40" href="/blok/{b.stage_id}/{b.region_code}"><span><strong>Listing {b.name}</strong><br /><span class="hint">{num(b.units)} unit tercatat</span></span><Badge of={blockStatus[b.status]} /></a></li>
				{/each}
				{#each data.tasks?.next ?? [] as d (d.id)}
					<li class="border-line not-first:border-t"><a class="flex items-center justify-between gap-4 px-5 py-3 hover:bg-teal-soft/40" href="/dokumen/{d.id}"><span><strong>{d.unit_name || d.unit_code}</strong><br /><span class="hint">{d.unit_address}{d.deadline ? `, paling lambat ${date(d.deadline)}` : ''}</span></span><Badge of={docStatus[d.status]} /></a></li>
				{/each}
			</ul>
		{:else}<Empty title="Tidak ada tugas yang menunggu" />{/if}
	</section>
{/if}

{#if data.work}
	<section class="mb-10">
		<div class="mb-3 flex items-baseline justify-between"><h2>Kegiatan berjalan</h2><a class="link text-sm" href="/kegiatan">Semua kegiatan</a></div>
		{#if data.work.boards.length}
			<ul class="grid gap-4 lg:grid-cols-2">
				{#each data.work.boards as { campaign, stage, board } (campaign.id)}
					<li class="card">
						<a class="text-lg font-bold hover:text-teal" href="/kegiatan/{campaign.id}">{campaign.name}</a>
						<p class="hint">Sampai {date(campaign.ends_on)}</p>
						{#if stage && board}
							{const done = $derived(board.counts.sent + board.counts.nonresponse)}
							{const root = $derived(`/kegiatan/${campaign.id}/tahap/${stage.id}`)}
							<p class="mt-4 mb-2 text-sm"><strong class="text-2xl">{percent(done, board.counts.target)}%</strong> selesai didata, {num(done)} dari {num(board.counts.target)}</p>
							<Progress counts={board.counts} expected={board.expected_pct} name={campaign.name} />
							<div class="mt-4 flex flex-wrap gap-x-6 gap-y-1 text-sm">
								<a class="link" href="{root}/periksa">{num(board.counts.waiting)} menunggu diperiksa</a>
								<a class="link" href={root}>{board.alerts.length ? `${board.alerts.length} perlu tindakan` : 'Lihat kemajuan'}</a>
							</div>
						{:else}<p class="mt-3 text-muted">Belum ada tahap pendataan.</p>{/if}
					</li>
				{/each}
			</ul>
		{:else}
			<Empty title="Tidak ada kegiatan yang berjalan">
				{#if data.work.preparing.length}{#each data.work.preparing as c (c.id)}<a class="link block" href="/kegiatan/{c.id}">Lanjutkan persiapan {c.name}</a>{/each}
				{:else if has('manajer_kegiatan')}<a class="link" href="/kegiatan/baru">Buat kegiatan</a>{/if}
			</Empty>
		{/if}
	</section>
{/if}

{#if shortcuts.length}
	<section>
		{#if data.work || data.tasks}<h2 class="mb-3">Menu lain</h2>{/if}
		<ul class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			{#each shortcuts as s (s.href)}
				<li><a class="card block h-full transition-colors hover:border-teal" href={s.href}><span class="text-lg font-bold text-teal-dark">{s.title}</span><span class="mt-1 block text-muted">{s.text}</span></a></li>
			{/each}
		</ul>
	</section>
{/if}
