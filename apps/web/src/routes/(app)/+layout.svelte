<script lang="ts">
	import House from '@lucide/svelte/icons/house';
	import Briefcase from '@lucide/svelte/icons/briefcase';
	import ClipboardCheck from '@lucide/svelte/icons/clipboard-check';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import ContactRound from '@lucide/svelte/icons/contact-round';
	import History from '@lucide/svelte/icons/history';
	import LogOut from '@lucide/svelte/icons/log-out';
	import MapPinned from '@lucide/svelte/icons/map-pinned';
	import Menu from '@lucide/svelte/icons/menu';
	import Users from '@lucide/svelte/icons/users';
	import X from '@lucide/svelte/icons/x';
	import { page } from '$app/state';
	import { CAMPAIGN_ROLES, type Role } from '#lib/roles.ts';
	let { data, children } = $props();

	const MENU: { href: string; label: string; icon: typeof House; roles?: Role[] }[] = [
		{ href: '/', label: 'Beranda', icon: House },
		{ href: '/tugas', label: 'Tugas saya', icon: ClipboardCheck, roles: ['petugas'] },
		{ href: '/kegiatan', label: 'Kegiatan', icon: Briefcase, roles: CAMPAIGN_ROLES },
		{ href: '/kuesioner', label: 'Kuesioner', icon: ClipboardList, roles: ['perancang_kuesioner'] },
		{ href: '/petugas', label: 'Petugas', icon: ContactRound, roles: ['manajer_kegiatan'] },
		{ href: '/wilayah', label: 'Wilayah', icon: MapPinned, roles: ['admin_sistem', 'manajer_kegiatan', 'metodolog'] },
		{ href: '/pengguna', label: 'Pengguna', icon: Users, roles: ['admin_sistem'] },
		{ href: '/audit', label: 'Catatan audit', icon: History, roles: ['admin_sistem'] }
	];
	const items = $derived(MENU.filter((m) => !m.roles || m.roles.some((r) => data.me.roles.includes(r))));
	const here = (href: string) =>
		href === '/' ? page.url.pathname === '/' : page.url.pathname === href || page.url.pathname.startsWith(href + '/');

	let open = $state(false);
	$effect(() => {
		void page.url.pathname;
		open = false;
	});
</script>

<a class="sr-only focus:not-sr-only focus:absolute focus:z-50 focus:bg-white focus:p-3" href="#isi">Langsung ke isi</a>

<div class="flex min-h-dvh flex-col lg:flex-row">
	<header class="flex items-center justify-between bg-navy px-4 py-2 text-white lg:hidden print:hidden">
		<a class="py-2 text-lg font-extrabold tracking-tight" href="/">AGORA</a>
		<button class="grid size-11 place-items-center rounded-lg hover:bg-navy-light focus-visible:outline-amber" aria-expanded={open} aria-controls="menu" aria-label="Menu" onclick={() => (open = !open)}>
			{#if open}<X />{:else}<Menu />{/if}
		</button>
	</header>

	<aside
		id="menu"
		class={[
			'print:hidden! flex-col bg-navy px-3 pb-4 text-white lg:sticky lg:top-0 lg:flex lg:h-dvh lg:w-60 lg:shrink-0 lg:overflow-y-auto lg:pt-6',
			open ? 'flex' : 'hidden'
		]}
	>
		<a class="mb-6 hidden px-3 text-2xl font-extrabold tracking-tight focus-visible:outline-amber lg:block" href="/">AGORA</a>
		<nav class="grid gap-1" aria-label="Menu utama">
			{#each items as item (item.href)}
				<a
					href={item.href}
					aria-current={here(item.href) ? 'page' : undefined}
					class={[
						'flex min-h-11 items-center gap-3 rounded-lg px-3 text-sm font-semibold transition-colors focus-visible:outline-amber',
						here(item.href) ? 'bg-teal text-white' : 'text-white/80 hover:bg-navy-light hover:text-white'
					]}
				>
					<item.icon size={20} aria-hidden="true" />{item.label}
				</a>
			{/each}
		</nav>
		<div class="mt-6 border-t border-white/15 pt-4 lg:mt-auto">
			<p class="truncate px-3 text-sm font-semibold">{data.me.name}</p>
			<a class="mt-1 flex min-h-10 items-center rounded-lg px-3 text-sm text-white/80 hover:bg-navy-light hover:text-white focus-visible:outline-amber" href="/akun">Akun saya</a>
			<form method="post" action="/keluar">
				<button class="flex min-h-10 w-full items-center gap-2 rounded-lg px-3 text-sm text-white/80 hover:bg-navy-light hover:text-white focus-visible:outline-amber">
					<LogOut size={16} aria-hidden="true" />Keluar
				</button>
			</form>
		</div>
	</aside>

	<main id="isi" class={['mx-auto w-full min-w-0 flex-1 px-4 py-6 sm:px-8', page.data.wide ? 'lg:py-5' : 'max-w-6xl lg:py-10']}>
		{@render children()}
	</main>
</div>
