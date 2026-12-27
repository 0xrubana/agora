import type { Isian, Nilai, Perubahan } from './types.ts';

export type Peristiwa = { id: string; waktu: string; perubahan: Perubahan };

/** crypto.randomUUID hanya ada di HTTPS, sedangkan uji di jaringan lokal sering memakai HTTP. */
export function uuid(): string {
	const b = crypto.getRandomValues(new Uint8Array(16));
	b[6] = ((b[6] ?? 0) & 0x0f) | 0x40;
	b[8] = ((b[8] ?? 0) & 0x3f) | 0x80;
	const hex = Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
	return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

/** Sama dengan `terapkan` di crates/agora-sync-proto. */
export function applyChange(isian: Isian, change: Perubahan) {
	const put = (nilai: Nilai, id: string, answer: Nilai[string] | null) => {
		if (answer) nilai[id] = answer;
		else delete nilai[id];
	};
	if (change.jenis === 'jawab') {
		const target = change.roster ? isian.baris[change.roster]?.find((r) => r.kunci === change.baris)?.nilai : isian.nilai;
		if (target) put(target, change.variabel, change.jawaban);
	} else if (change.jenis === 'tambah_baris') {
		isian.baris[change.roster] ??= [];
		const rows = isian.baris[change.roster];
		if (!rows?.some((r) => r.kunci === change.baris)) rows?.push({ kunci: change.baris, nilai: {} });
	} else if (change.jenis === 'hapus_baris') {
		isian.baris[change.roster] = (isian.baris[change.roster] ?? []).filter((r) => r.kunci !== change.baris);
	} else isian.alasan[change.kunci] = change.teks;
}
