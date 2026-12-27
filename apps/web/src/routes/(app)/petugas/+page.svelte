<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import Alert from '#lib/components/Alert.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import CsvField from '#lib/components/CsvField.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import TemporaryPassword from '#lib/components/TemporaryPassword.svelte';
	let { data, form } = $props();
	const account = $derived(form && 'account' in form ? form.account : undefined);
	let role = $state('petugas');
</script>

{#snippet fields(w?: Schemas['Worker'])}
	{#if w}<input type="hidden" name="id" value={w.id} />{/if}
	<div class="grid gap-5 sm:grid-cols-2">
		<Field label="Kode petugas" name="code" required maxlength={64} value={w?.code} />
		<Field label="Nama" name="name" required maxlength={120} value={w?.name} />
		<Field label="Email" name="email" type="email" value={w?.email} hint="Dipakai untuk akun masuk." />
		<Field label="Telepon" name="phone" type="tel" value={w?.phone} />
	</div>
	<Field label="Kode wilayah asal" name="region_code" inputmode="numeric" value={w?.region_code} hint="Dipakai untuk membagi tugas yang berdekatan." />
	<Field label="Catatan" name="notes" value={w?.notes} />
	{#if w}<label class="choice"><input type="checkbox" name="active" checked={w.active} />Masih aktif</label>{/if}
{/snippet}

<PageHead title="Petugas" note="Daftar semua petugas dan pengawas organisasi. Penerimaan per kegiatan diatur di halaman kegiatannya.">
	{#snippet actions()}
		<FormModal label="Unggah CSV" title="Unggah daftar petugas" action="?/import" submit="Unggah">
			<CsvField name="petugas" sample={'kode;nama;telepon;email;wilayah\nP001;Ani Lestari;081200000001;ani@contoh.id;3171\n'} />
		</FormModal>
		<FormModal label="Tambah petugas" action="?/save" submit="Tambah petugas" kind="btn btn-primary">{@render fields()}</FormModal>
	{/snippet}
</PageHead>
<Alert ok={form && 'ok' in form ? form.ok : null} />
{#if account}<TemporaryPassword name={account.user.name} email={account.user.email} password={account.temporary_password} />{/if}

<form class="mb-4 flex max-w-lg gap-2" role="search">
	<input class="input" type="search" name="q" value={data.q} placeholder="Nama atau kode" aria-label="Cari petugas" />
	<button class="btn">Cari</button>
</form>
{#if data.workers.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Nama</th><th>Kode</th><th>Kontak</th><th>Wilayah</th><th class="num">Kegiatan diikuti</th><th>Akun masuk</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
			<tbody>
				{#each data.workers as w (w.id)}
					<tr>
						<td class="font-semibold">{w.name}{#if !w.active}<span class="badge ml-2">Nonaktif</span>{/if}</td>
						<td>{w.code}</td>
						<td>{w.email || 'Belum ada email'}{#if w.phone}<br /><span class="hint">{w.phone}</span>{/if}</td>
						<td>{w.region_code}</td>
						<td class="num">{w.campaigns}</td>
						<td>
							{#if w.user_id}<Badge of={{ label: 'Ada', tone: 'badge-ok' }} />
							{:else}
								<FormModal label="Buat akun" title={`Buat akun untuk ${w.name}`} action="?/account" submit="Buat akun" kind="link" note="Kata sandi sementaranya tampil sekali setelah ini.">
									<input type="hidden" name="id" value={w.id} />
									<Field label="Bertugas sebagai">
										{#snippet control(id)}<select {id} class="input" name="role" bind:value={role}><option value="petugas">Petugas</option><option value="pengawas">Pengawas</option></select>{/snippet}
									</Field>
									{#if role === 'pengawas'}
										<Field label="Kegiatan yang diawasi">
											{#snippet control(id)}<select {id} class="input" name="campaign_id" required>{#each data.campaigns as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</select>{/snippet}
										</Field>
										<Field label="Kode wilayah yang diawasi" name="region_code" inputmode="numeric" hint="Kosongkan untuk semua wilayah kegiatan." />
									{/if}
								</FormModal>
							{/if}
						</td>
						<td><FormModal label="Ubah" title={`Ubah ${w.name}`} action="?/save" submit="Simpan perubahan" kind="link">{@render fields(w)}</FormModal></td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}
	<Empty title={data.q ? 'Tidak ada petugas yang cocok' : 'Belum ada petugas'}>{data.q ? 'Coba potongan nama yang lebih pendek.' : 'Tambah satu per satu, atau unggah daftarnya sekaligus.'}</Empty>
{/if}
