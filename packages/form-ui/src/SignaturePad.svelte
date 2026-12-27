<script lang="ts">
	let { onsave }: { onsave: (image: Blob) => void } = $props();
	let canvas: HTMLCanvasElement | undefined = $state();
	let drawing = false;
	let empty = $state(true);

	const at = (e: PointerEvent): [number, number] => {
		const box = canvas!.getBoundingClientRect();
		return [((e.clientX - box.left) / box.width) * canvas!.width, ((e.clientY - box.top) / box.height) * canvas!.height];
	};
	function start(e: PointerEvent) {
		const pen = canvas!.getContext('2d')!;
		if (empty) {
			pen.fillStyle = '#fff';
			pen.fillRect(0, 0, canvas!.width, canvas!.height);
		}
		canvas!.setPointerCapture(e.pointerId);
		drawing = true;
		empty = false;
		pen.lineWidth = 3;
		pen.lineCap = pen.lineJoin = 'round';
		pen.strokeStyle = '#032539';
		pen.beginPath();
		pen.moveTo(...at(e));
	}
	function move(e: PointerEvent) {
		if (!drawing) return;
		const pen = canvas!.getContext('2d')!;
		pen.lineTo(...at(e));
		pen.stroke();
	}
	function clear() {
		canvas!.getContext('2d')!.clearRect(0, 0, canvas!.width, canvas!.height);
		empty = true;
	}
</script>

<canvas
	bind:this={canvas}
	width="800"
	height="300"
	class="aspect-[8/3] w-full max-w-lg touch-none rounded-lg border border-control bg-white"
	aria-label="Tanda tangan di sini"
	onpointerdown={start}
	onpointermove={move}
	onpointerup={() => (drawing = false)}
></canvas>
<div class="flex gap-2">
	<button type="button" class="btn" disabled={empty} onclick={() => canvas!.toBlob((b) => b && onsave(b), 'image/png')}>Simpan tanda tangan</button>
	<button type="button" class="btn" disabled={empty} onclick={clear}>Ulangi</button>
</div>
