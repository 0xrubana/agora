<script lang="ts">
	/** Map of region boundaries without a base map, so no location is sent to third parties. */
	type Position = [number, number];
	type Feature = {
		geometry: { type: 'Polygon'; coordinates: Position[][] } | { type: 'MultiPolygon'; coordinates: Position[][][] };
		properties: { code?: string; name?: string };
	};
	let {
		areas,
		points = [],
		onpick
	}: {
		areas: { features?: Feature[] };
		points?: { lat: number; lon: number; label: string }[];
		onpick?: (code: string) => void;
	} = $props();

	const shapes = $derived(
		(areas.features ?? []).map((f) => ({
			code: f.properties.code ?? '',
			name: f.properties.name ?? '',
			rings: f.geometry.type === 'Polygon' ? f.geometry.coordinates : f.geometry.coordinates.flat()
		}))
	);
	const frame = $derived.by(() => {
		const all: Position[] = [...shapes.flatMap((s) => s.rings.flat()), ...points.map((p): Position => [p.lon, p.lat])];
		if (!all.length) return null;
		let [west, east, south, north] = [Infinity, -Infinity, Infinity, -Infinity];
		for (const [x, y] of all) {
			west = Math.min(west, x);
			east = Math.max(east, x);
			south = Math.min(south, y);
			north = Math.max(north, y);
		}
		// One degree of longitude shrinks with latitude.
		const squeeze = Math.cos((((south + north) / 2) * Math.PI) / 180);
		const width = Math.max((east - west) * squeeze, 1e-4);
		const height = Math.max(north - south, 1e-4);
		const scale = Math.min(760 / width, 400 / height);
		return {
			w: width * scale + 40,
			h: height * scale + 40,
			at: ([x, y]: Position) => [(x - west) * squeeze * scale + 20, (north - y) * scale + 20] as Position
		};
	});
	const path = (rings: Position[][]) =>
		rings.map((r) => `M${r.map((p) => frame!.at(p).map((n) => n.toFixed(1)).join(' ')).join('L')}Z`).join('');
</script>

{#if frame}
	<svg viewBox={`0 0 ${frame.w} ${frame.h}`} class="max-h-[26rem] w-full rounded-xl border border-line bg-white" role="group" aria-label="Peta wilayah">
		{#each shapes as s (s.code)}
			{#if onpick}
				<path
					d={path(s.rings)}
					fill-rule="evenodd"
					class="cursor-pointer fill-teal-soft stroke-teal stroke-[1.5] transition-colors hover:fill-amber-soft focus-visible:fill-amber-soft"
					role="button"
					tabindex="0"
					aria-label={`Buka ${s.name}`}
					onclick={() => onpick(s.code)}
					onkeydown={(e) => e.key === 'Enter' && onpick(s.code)}
				><title>{s.name} ({s.code})</title></path>
			{:else}
				<path d={path(s.rings)} fill-rule="evenodd" class="fill-teal-soft stroke-teal stroke-[1.5]"><title>{s.name} ({s.code})</title></path>
			{/if}
		{/each}
		{#each points as p, i (i)}
			{const [x, y] = $derived(frame.at([p.lon, p.lat]))}
			<circle cx={x} cy={y} r="6" class="fill-amber stroke-white stroke-2"><title>{p.label}</title></circle>
		{/each}
	</svg>
{/if}
