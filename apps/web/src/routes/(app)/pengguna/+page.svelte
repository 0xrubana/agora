<script lang="ts">
	import Empty from '#lib/components/Empty.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import { roleLabel } from '#lib/roles.ts';
	let { data } = $props();
	const link = (page: number) => `/pengguna?${new URLSearchParams({ q: data.q, hal: String(page) })}`;
</script>

<PageHead title="Pengguna">
	{#snippet actions()}<a class="btn btn-primary" href="/pengguna/baru">Tambah pengguna</a>{/snippet}
</PageHead>
<form class="mb-4 flex max-w-lg gap-2" role="search">
	<input class="input" type="search" name="q" value={data.q} placeholder="Nama atau email" aria-label="Cari pengguna" />
	<button class="btn">Cari</button>
</form>
{#if data.items.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Nama</th><th>Email</th><th>Peran</th><th>Status</th></tr></thead>
			<tbody>
				{#each data.items as user (user.id)}
					<tr>
						<td><a class="link" href="/pengguna/{user.id}">{user.name}</a></td>
						<td>{user.email}</td>
						<td>{user.roles.map(roleLabel).join(', ') || 'Belum ada'}</td>
						<td>
							{#if !user.active}<span class="badge">Nonaktif</span>
							{:else if user.must_change_password}<span class="badge badge-notice">Sandi sementara</span>
							{:else}<span class="badge badge-ok">Aktif</span>{/if}
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}
	<Empty title="Tidak ada pengguna yang cocok">Coba potongan nama atau email yang lebih pendek.</Empty>
{/if}
<div class="mt-3 flex items-center gap-4">
	<span class="hint">{data.total} pengguna{data.pages > 1 ? `, halaman ${data.page} dari ${data.pages}` : ''}</span>
	{#if data.page > 1}<a class="link" href={link(data.page - 1)}>Sebelumnya</a>{/if}
	{#if data.page < data.pages}<a class="link" href={link(data.page + 1)}>Berikutnya</a>{/if}
</div>
