<script lang="ts">
	import { enhance } from '$app/forms';
	import Alert from '#lib/components/Alert.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import { actionLabel } from '#lib/audit.ts';
	import { dateTime } from '#lib/format.ts';
	let { data, form } = $props();
</script>

<PageHead title="Catatan audit" note="Setiap perubahan dan pembukaan isian dicatat, dan catatannya tidak bisa diubah atau dihapus." />
<Alert ok={form?.ok} error={form?.error} />
<div class="mb-6 grid gap-4 lg:grid-cols-2">
	<form method="post" action="?/settings" class="card flex flex-wrap items-center justify-between gap-4" {@attach enhance(() => ({ update }) => update({ reset: false }))}>
		<label class="choice"><input type="checkbox" name="require_two_factor" checked={data.org.require_two_factor} />
			<span class="grid"><span class="font-medium">Wajibkan autentikasi dua faktor</span><span class="hint">Yang belum mendaftar diminta mendaftar saat membuka AGORA.</span></span>
		</label>
		<button class="btn">Simpan</button>
	</form>
	<div class="card">
		<h2>Antrean email</h2>
		<p class="mt-1">{data.queue.waiting} menunggu, {data.queue.sent} terkirim, {data.queue.failed} gagal.</p>
		{#if !data.queue.configured}<p class="hint mt-1">Server email belum diatur, jadi email belum dikirim. Isi AGORA_SMTP_URL dan AGORA_EMAIL_FROM di server.</p>{/if}
	</div>
</div>
{#if data.entries.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Waktu</th><th>Pengguna</th><th>Tindakan</th></tr></thead>
			<tbody>
				{#each data.entries as e (e.id)}
					<tr><td class="whitespace-nowrap">{dateTime(e.at)}</td><td>{e.user_name}</td><td>{actionLabel(e.action)}<br /><span class="hint break-all">{e.target}</span></td></tr>
				{/each}
			</tbody>
		</table>
	</div>
	<div class="mt-3 flex gap-4">
		{#if data.before}<a class="link" href="/audit">Terbaru</a>{/if}
		{#if data.entries.length >= 50}<a class="link" href={`?sebelum=${data.entries.at(-1)?.id}`}>Lebih lama</a>{/if}
	</div>
{:else}<Empty title="Belum ada catatan" />{/if}
