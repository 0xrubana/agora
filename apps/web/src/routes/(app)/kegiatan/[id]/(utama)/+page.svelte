<script lang="ts">
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Empty from '#lib/components/Empty.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import StageFields from '#lib/components/StageFields.svelte';
	import { date, num } from '#lib/format.ts';
	import { stageKind } from '#lib/labels.ts';
	let { data } = $props();
	const c = $derived(data.campaign);
	const manager = $derived(data.me.roles.includes('manajer_kegiatan'));
	const missing = $derived(c.stages.filter((s) => s.kind === 'pendataan' && !s.form_id));
	const link = (s: (typeof c.stages)[number]) => (s.kind === 'sampling' ? `/kegiatan/${c.id}/sampel` : `/kegiatan/${c.id}/tahap/${s.id}`);
</script>

{#if manager && c.status === 'persiapan' && c.stages.length}
	<div class="alert mb-5">
		{#if missing.length}Pilih kuesioner untuk tahap {missing.map((s) => s.name).join(', ')} sebelum memulai kegiatan.
		{:else}Susunan tahap sudah siap. Unggah <a class="link" href="/kegiatan/{c.id}/unit">daftar unit</a> dan terima <a class="link" href="/kegiatan/{c.id}/petugas">petugas</a>, lalu mulai kegiatan.{/if}
	</div>
{/if}

{#if c.stages.length}
	<ol class="relative grid gap-4 border-l-2 border-teal/30 pl-6">
		{#each c.stages as s (s.id)}
			<li class="relative">
				<span class={['absolute top-7 -left-[1.95rem] size-3 rounded-full ring-4 ring-blush', c.status === 'berjalan' ? 'bg-amber' : 'bg-teal']}></span>
				<div class="card flex flex-wrap items-center justify-between gap-4">
					<div>
						<h2><a class="hover:text-teal" href={link(s)}>{s.name}</a></h2>
						<p class="hint">{stageKind[s.kind].label}, {date(s.starts_on)} sampai {date(s.ends_on)}{s.target ? `, target ${num(s.target)}` : ''}</p>
						{#if s.kind === 'pendataan' && !s.form_id}<span class="badge badge-notice mt-2">Belum ada kuesioner</span>{/if}
					</div>
					<div class="flex flex-wrap items-center gap-2">
						{#if manager}
							<FormModal label="Ubah" title="Ubah tahap" action="?/stage" submit="Simpan tahap"><StageFields stage={s} forms={data.forms} campaign={c} /></FormModal>
							{#if c.status === 'persiapan'}<ActionButton label="Hapus" action="?/remove" fields={{ id: s.id }} kind="btn btn-danger" ask={`Hapus tahap ${s.name}?`} />{/if}
						{/if}
						<a class="btn" href={link(s)}>Buka</a>
					</div>
				</div>
			</li>
		{/each}
	</ol>
{:else}
	<Empty title="Belum ada tahap">Survei kecil cukup dengan satu tahap pendataan. Survei bersampel biasanya memakai listing, penarikan sampel, lalu pendataan.</Empty>
{/if}
{#if manager}
	<div class="mt-5"><FormModal label="Tambah tahap" action="?/stage" submit="Tambah tahap"><StageFields forms={data.forms} campaign={c} /></FormModal></div>
{/if}
