/** Ringkasan per peran. Bagian yang gagal dimuat dilewati, supaya beranda tetap terbuka. */
export const load = async ({ locals }) => {
	const roles = locals.user?.roles ?? [];
	const has = (...any: string[]) => roles.some((r) => any.includes(r));
	const runs = async () => {
		const { data = [] } = await locals.api.GET('/v1/campaigns');
		const running = data.filter((c) => c.status === 'berjalan').slice(0, 4);
		const boards = await Promise.all(
			running.map(async (c) => {
				const detail = (await locals.api.GET('/v1/campaigns/{id}', { params: { path: { id: c.id } } })).data;
				const stage = detail?.stages.filter((s) => s.kind === 'pendataan').at(-1);
				const board = stage && (await locals.api.GET('/v1/stages/{id}/dashboard', { params: { path: { id: stage.id } } })).data;
				return { campaign: c, stage, board };
			})
		);
		return { boards, preparing: data.filter((c) => c.status === 'persiapan') };
	};
	const [work, own, blocks] = await Promise.all([
		has('manajer_kegiatan', 'pengawas') ? runs().catch(() => null) : null,
		has('petugas') ? locals.api.GET('/v1/me/responses', { params: { query: {} } }).catch(() => null) : null,
		has('petugas') ? locals.api.GET('/v1/me/blocks').catch(() => null) : null
	]);
	const items = own?.data?.items ?? [];
	return {
		work,
		tasks: own?.data ? { returned: items.filter((d) => d.status === 'dikembalikan').length, next: items.filter((d) => ['dikembalikan', 'dikerjakan', 'ditugaskan'].includes(d.status)).slice(0, 5) } : null,
		blocks: (blocks?.data ?? []).filter((b) => !['diajukan', 'disahkan'].includes(b.status))
	};
};
