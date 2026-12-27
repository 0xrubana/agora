<script lang="ts">
	let {
		id,
		value,
		decimal,
		onchange
	}: { id: string; value: unknown; decimal: boolean; onchange: (value: number | string | null) => void } = $props();

	const show = (v: unknown) => (typeof v === 'number' ? String(v).replace('.', ',') : typeof v === 'string' ? v : '');

	// Titik sengaja ditolak: "1.000" bisa berarti seribu atau satu. Yang tidak terbaca diteruskan
	// apa adanya, supaya mesin yang memberi pesan.
	function read(text: string) {
		const clean = text.trim();
		if (!clean) return null;
		const pattern = decimal ? /^-?\d+(,\d+)?$/ : /^-?\d+$/;
		return pattern.test(clean) ? Number(clean.replace(',', '.')) : clean;
	}

	let typed = $state<string>();
	// Yang diketik dipertahankan selama artinya sama, misalnya "1,50" untuk 1.5.
	const text = $derived(typed !== undefined && read(typed) === (value ?? null) ? typed : show(value));
</script>

<input
	{id}
	class="input"
	inputmode={decimal ? 'decimal' : 'numeric'}
	autocomplete="off"
	value={text}
	oninput={(e) => {
		typed = e.currentTarget.value;
		onchange(read(typed));
	}}
/>
