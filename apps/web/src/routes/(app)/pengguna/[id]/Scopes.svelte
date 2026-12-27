<script lang="ts">
	import type { Schemas } from '@agora/api-client';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormModal from '#lib/components/FormModal.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { roleLabel, type Role } from '#lib/roles.ts';
	let { scopes, roles, campaigns }: { scopes: Schemas['Scope'][]; roles: Role[]; campaigns: Schemas['CampaignSummary'][] } = $props();
	const limited = $derived(roles.filter((r) => r !== 'admin_sistem' && r !== 'perancang_kuesioner'));
	const campaign = (id: string | null | undefined) => (id ? (campaigns.find((c) => c.id === id)?.name ?? 'Kegiatan lain') : 'Semua kegiatan');
</script>

<section class="card mt-5">
	<h2>Cakupan peran</h2>
	<p class="mt-1 text-muted">Peran tanpa batasan berlaku di semua kegiatan dan wilayah.</p>
	{#if scopes.length}
		<ul class="mt-3">
			{#each scopes as s, i (i)}
				<li class="flex items-center justify-between gap-4 border-t border-line py-2">
					<span><strong>{roleLabel(s.role)}</strong><br /><span class="hint">{campaign(s.campaign_id)}, {s.region_code ? `wilayah ${s.region_code}` : 'semua wilayah'}</span></span>
					<ActionButton label="Hapus" action="?/scopes" fields={{ scopes: JSON.stringify(scopes.filter((_, n) => n !== i)) }} kind="link text-danger" ask="Hapus batasan ini? Bila ini batasan terakhir untuk perannya, peran itu berlaku di mana saja." />
				</li>
			{/each}
		</ul>
	{/if}
	{#if limited.length}
		<div class="mt-3">
			<FormModal label="Tambah batasan" action="?/scopes" submit="Tambah">
				<input type="hidden" name="scopes" value={JSON.stringify(scopes)} />
				<SelectField label="Peran" name="role" required value={limited[0]} options={limited.map((r) => ({ id: r, name: roleLabel(r) }))} />
				<SelectField label="Kegiatan" name="campaign" empty="Semua kegiatan" options={campaigns.map((c) => ({ id: c.id, name: c.name }))} />
				<Field label="Kode wilayah (boleh kosong)" name="region" inputmode="numeric" hint="Berlaku juga untuk semua wilayah di bawahnya." />
			</FormModal>
		</div>
	{/if}
</section>
