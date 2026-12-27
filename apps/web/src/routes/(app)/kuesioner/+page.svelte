<script lang="ts">
	import Empty from '#lib/components/Empty.svelte';
	import PageHead from '#lib/components/PageHead.svelte';
	import { dateTime } from '#lib/format.ts';
	let { data } = $props();
</script>

<PageHead title="Kuesioner">
	{#snippet actions()}<a class="btn btn-primary" href="/kuesioner/baru">Buat kuesioner</a>{/snippet}
</PageHead>
{#if data.forms.length}
	<div class="table-wrap">
		<table class="table">
			<thead><tr><th>Judul</th><th>Kode</th><th>Status</th><th>Terakhir diubah</th></tr></thead>
			<tbody>
				{#each data.forms as form (form.id)}
					<tr>
						<td><a class="link" href="/kuesioner/{form.id}">{form.title}</a></td>
						<td>{form.code}</td>
						<td>
							<span class="flex flex-wrap gap-1.5">
								{#if form.published}<span class="badge badge-ok">Terbit versi {form.published}</span>{/if}
								{#if form.draft}<span class="badge badge-notice">Draf versi {form.draft}</span>{/if}
							</span>
						</td>
						<td class="whitespace-nowrap">{dateTime(form.updated_at)}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}
	<Empty title="Belum ada kuesioner">Mulai dari kerangka singkat atau dari contoh pendataan keluarga.</Empty>
{/if}
