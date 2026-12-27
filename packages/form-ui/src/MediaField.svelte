<script lang="ts">
	import { uuid } from './events.ts';
	import SignaturePad from './SignaturePad.svelte';
	import type { MediaStore, Variable } from './types.ts';

	let {
		uid,
		kind,
		value,
		media,
		onchange
	}: {
		uid: string;
		kind: Variable['data_type'];
		value: { id: string; mime: string } | null;
		media?: MediaStore;
		onchange: (value: { id: string; mime: string } | null) => void;
	} = $props();

	const ACCEPT: Partial<Record<Variable['data_type'], string>> = { foto: 'image/*', audio: 'audio/*', berkas: '.pdf,image/*,audio/*' };
	const MAX_SIDE = 1600;
	let status = $state('');


	/** Shrinks the photo; redrawing also drops metadata such as location and phone model. */
	async function shrink(file: Blob): Promise<Blob> {
		const image = await createImageBitmap(file);
		const scale = Math.min(1, MAX_SIDE / Math.max(image.width, image.height));
		const canvas = document.createElement('canvas');
		canvas.width = Math.round(image.width * scale);
		canvas.height = Math.round(image.height * scale);
		canvas.getContext('2d')?.drawImage(image, 0, 0, canvas.width, canvas.height);
		return new Promise((done, fail) => canvas.toBlob((b) => (b ? done(b) : fail(new Error('gambar'))), 'image/jpeg', 0.82));
	}

	async function save(file: Blob) {
		if (!media) return;
		status = 'Mengunggah…';
		try {
			const blob = file.type.startsWith('image/') && kind !== 'tanda_tangan' ? await shrink(file) : file;
			const id = uuid();
			const problem = await media.save(id, blob);
			if (problem) return void (status = problem);
			onchange({ id, mime: blob.type });
			status = '';

		} catch {
			status = 'Berkas ini tidak bisa dibaca. Coba berkas lain.';
		}
	}
</script>

{#if value}
	{#if media}
		{#if value.mime.startsWith('image/')}<img class="max-h-60 w-fit max-w-full rounded-lg border border-line bg-white" src={media.url(value.id)} alt="Berkas yang diunggah" />
		{:else if value.mime.startsWith('audio/')}<audio class="w-full max-w-md" controls src={media.url(value.id)}></audio>
		{:else}<a class="link" href={media.url(value.id)} target="_blank" rel="noreferrer">Buka berkas</a>{/if}
	{/if}
	<div class="flex gap-4"><button type="button" class="link" onclick={() => onchange(null)}>Hapus</button></div>
{:else if !media}
	<p class="hint">{kind === 'tanda_tangan' ? 'Tanda tangan' : 'Berkas'} ditambahkan saat pengisian sungguhan.</p>
{:else if kind === 'tanda_tangan'}
	<SignaturePad onsave={save} />
{:else}
	<input id={uid} class="input py-2 file:mr-3 file:rounded-md file:border-0 file:bg-teal-soft file:px-3 file:py-1 file:text-sm file:font-semibold file:text-teal-dark" type="file" accept={ACCEPT[kind]} capture={kind === 'foto' ? 'environment' : undefined} onchange={(e) => e.currentTarget.files?.[0] && save(e.currentTarget.files[0])} />
{/if}
{#if status}<p class="hint" role="status">{status}</p>{/if}
