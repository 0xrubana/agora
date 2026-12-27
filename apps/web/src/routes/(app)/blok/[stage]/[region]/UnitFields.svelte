<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import Field from '#lib/components/Field.svelte';
	let { unit }: { unit?: Schemas['Unit'] } = $props();
	// svelte-ignore state_referenced_locally -- initial form values
	let lat = $state(unit?.identity.lat?.toString() ?? '');
	// svelte-ignore state_referenced_locally
	let lon = $state(unit?.identity.lon?.toString() ?? '');
	let status = $state('');
	function locate() {
		status = 'Mencari lokasi…';
		navigator.geolocation.getCurrentPosition(
			({ coords }) => {
				lat = coords.latitude.toFixed(6);
				lon = coords.longitude.toFixed(6);
				status = `Akurasi ${Math.round(coords.accuracy)} meter.`;
			},
			() => (status = "Your location is not available. Check the browser's location permission."),
			{ enableHighAccuracy: true, timeout: 20_000 }
		);
	}
</script>

<Field label="Nama kepala rumah tangga atau usaha" name="name" value={unit?.identity.name} />
<Field label="Alamat" name="address" required value={unit?.identity.address} />
<div class="grid gap-5 sm:grid-cols-2">
	<Field label="Telepon (boleh kosong)" name="phone" type="tel" value={unit?.identity.phone} />
	<Field label="Email (boleh kosong)" name="email" type="email" value={unit?.identity.email} />
	<Field label="Lintang" name="lat" inputmode="decimal" bind:value={lat} />
	<Field label="Bujur" name="lon" inputmode="decimal" bind:value={lon} />
</div>
<div class="flex flex-wrap items-center gap-3"><button type="button" class="btn" onclick={locate}>Ambil lokasi sekarang</button><span class="hint" role="status">{status}</span></div>
<Field label="Ukuran" name="size" type="number" min={1} value={unit?.size ?? 1} hint="Misalnya jumlah anggota rumah tangga. Dipakai pada penarikan sampel sebanding ukuran." />
