<script lang="ts">
	let {
		id,
		value,
		decimal,
		onchange
	}: { id: string; value: unknown; decimal: boolean; onchange: (value: number | string | null) => void } = $props();

	const show = (v: unknown) => (typeof v === 'number' ? String(v).replace('.', ',') : typeof v === 'string' ? v : '');

	// Dots are rejected on purpose: "1.000" could mean one thousand or one. Anything unreadable is
	// passed on as is, so that the engine reports it.
	function read(text: string) {
		const clean = text.trim();
		if (!clean) return null;
		const pattern = decimal ? /^-?\d+(,\d+)?$/ : /^-?\d+$/;
		return pattern.test(clean) ? Number(clean.replace(',', '.')) : clean;
	}

	let typed = $state<string>();
	// What was typed is kept as long as it means the same, for example "1,50" for 1.5.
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
