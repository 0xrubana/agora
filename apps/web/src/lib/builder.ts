import { validCode, type BarisUji, type BlokLengkap, type Isian, type ModelLengkap, type NilaiUji, type Tampilan, type Uji, type VariabelLengkap } from '@agora/form-ui';

export type Kind = VariabelLengkap['tipe'];

export const KINDS: { id: Kind; name: string }[] = [
	{ id: 'pilihan', name: 'Pilih satu' },
	{ id: 'pilihan_ganda', name: 'Pilih beberapa' },
	{ id: 'teks', name: 'Teks' },
	{ id: 'bulat', name: 'Bilangan bulat' },
	{ id: 'desimal', name: 'Bilangan desimal' },
	{ id: 'tanggal', name: 'Tanggal' },
	{ id: 'lokasi', name: 'Titik lokasi' },
	{ id: 'foto', name: 'Foto' },
	{ id: 'audio', name: 'Rekaman suara' },
	{ id: 'tanda_tangan', name: 'Tanda tangan' },
	{ id: 'berkas', name: 'Berkas' }
];
export const isChoice = (kind: Kind) => kind === 'pilihan' || kind === 'pilihan_ganda';
export const isNumber = (kind: Kind) => kind === 'bulat' || kind === 'desimal';

/** Kode dari teks bebas, unik, dan bukan kata kunci. */
export function newCode(text: string, taken: string[], fallback = 'pertanyaan'): string {
	const words = text
		.toLowerCase()
		.normalize('NFD')
		.replace(/[^a-z0-9\s_]/g, '')
		.trim()
		.split(/[\s_]+/)
		.slice(0, 4)
		.join('_')
		.slice(0, 40);
	const base = validCode(words) ? words : validCode(`${fallback}_${words}`) && words ? `${fallback}_${words}` : fallback;
	let code = base;
	for (let n = 2; taken.includes(code) || !validCode(code); n++) code = `${base}_${n}`;
	return code;
}

export const takenCodes = (m: ModelLengkap) => [...m.variabel.map((v) => v.kode), ...m.roster.map((r) => r.kode)];

/** Variabel satu roster harus berurutan, karena ditulis dalam satu kelompok. */
export function insertVariable(m: ModelLengkap, v: VariabelLengkap) {
	const last = m.variabel.findLastIndex((x) => x.roster === v.roster);
	m.variabel.splice(last < 0 ? m.variabel.length : last + 1, 0, v);
}

export function addQuestion(m: ModelLengkap, block: BlokLengkap, text: string, kind: Kind) {
	const kode = newCode(text, takenCodes(m));
	const v: VariabelLengkap = { id: `v_${kode}`, kode, label: { [m.bahasa]: text }, tipe: kind, kerahasiaan: 'umum', ...(block.roster && { roster: block.roster }) };
	insertVariable(m, v);
	setKind(m, v, kind);
	block.pertanyaan.push({ variabel: kode, teks: { wawancara: { [m.bahasa]: text } }, wajib: true });
}

export function setKind(m: ModelLengkap, v: VariabelLengkap, kind: Kind) {
	v.tipe = kind;
	delete v.ke;
	delete v.saring;
	delete v.kecuali_diri;
	if (!isNumber(kind)) delete v.satuan;
	if (!isChoice(kind)) delete v.daftar_kode;
	else if (!v.daftar_kode) {
		const kode = newCode(`pilihan ${v.kode}`, m.daftar_kode.map((l) => l.kode), 'pilihan');
		m.daftar_kode.push({ kode, pilihan: [{ kode: 1, label: { [m.bahasa]: 'Ya' } }, { kode: 2, label: { [m.bahasa]: 'Tidak' } }] });
		v.daftar_kode = kode;
	}
	dropLists(m);
}

function dropLists(m: ModelLengkap) {
	m.daftar_kode = m.daftar_kode.filter((l) => m.variabel.some((v) => v.daftar_kode === l.kode));
}

/** Bagian ganjil berada di dalam tanda kutip, jadi bukan nama variabel. */
const mentions = (formula: string | undefined, code: string) =>
	!!formula?.split('"').some((part, i) => i % 2 === 0 && new RegExp(`\\b${code}\\b`).test(part));

/** Aturan dan syarat tampil yang memakai satu variabel. */
export function dependents(m: ModelLengkap, code: string) {
	return {
		rules: m.rule.filter((r) => r.pada === code || mentions(r.bila, code)),
		questions: m.blok.flatMap((b) => b.pertanyaan).filter((q) => q.variabel !== code && mentions(q.tampil_bila, code))
	};
}

/** Aturan yang memakai pertanyaan ini ikut dihapus, dan syarat tampil yang memakainya dikosongkan. */
export function removeQuestion(m: ModelLengkap, block: BlokLengkap, index: number) {
	const [q] = block.pertanyaan.splice(index, 1);
	if (!q || m.blok.some((b) => b.pertanyaan.some((x) => x.variabel === q.variabel))) return;
	const { rules, questions } = dependents(m, q.variabel);
	m.rule = m.rule.filter((r) => !rules.includes(r));
	for (const other of questions) delete other.tampil_bila;
	m.variabel = m.variabel.filter((v) => v.kode !== q.variabel);
	dropLists(m);
}

export function removeBlock(m: ModelLengkap, index: number) {
	const block = m.blok[index];
	if (!block) return;
	while (block.pertanyaan.length) removeQuestion(m, block, 0);
	m.blok.splice(index, 1);
	m.roster = m.roster.filter((r) => m.variabel.some((v) => v.roster === r.kode));
}

/** Blok biasa, daftar baru dengan barisnya sendiri, atau pertanyaan untuk setiap baris daftar yang ada. */
export function addBlock(m: ModelLengkap, title: string, kind: 'sekali' | 'daftar' | 'tiap', roster: string) {
	const text = (t: string) => ({ [m.bahasa]: t });
	const kode = newCode(title, m.blok.map((b) => b.kode), 'bagian');
	const block: BlokLengkap = { id: `b_${kode}`, kode, judul: text(title), pertanyaan: [] };
	if (kind === 'daftar') {
		const list = newCode(roster, takenCodes(m), 'daftar');
		const name = newCode('nama', [...takenCodes(m), list], 'nama');
		m.roster.push({ id: `r_${list}`, kode: list, label: text(roster), label_baris: name });
		insertVariable(m, { id: `v_${name}`, kode: name, label: text('Nama'), tipe: 'teks', kerahasiaan: 'rahasia', roster: list });
		block.roster = list;
		block.cara = 'daftar_baris';
		block.pertanyaan.push({ variabel: name, teks: { wawancara: text('Siapa nama {urutan}?'.replace('{urutan}', `${roster.toLowerCase()} ke-{urutan}`)) }, wajib: true });
	} else if (kind === 'tiap') {
		block.roster = roster;
		block.cara = 'tiap_baris';
	}
	m.blok.push(block);
}

/** Mengganti kode variabel di semua tempat. Id-nya tetap, supaya data lama tetap tersambung. */
export function renameVariable(m: ModelLengkap, from: string, to: string) {
	const word = new RegExp(`\\b${from}\\b`, 'g');
	// Bagian ganjil berada di dalam tanda kutip, jadi bukan nama variabel.
	const formula = (text: string) =>
		text
			.split('"')
			.map((part, i) => (i % 2 ? part : part.replace(word, to)))
			.join('"');
	const inText = (text: Record<string, string>) => {
		for (const key in text) text[key] = (text[key] ?? '').replace(new RegExp(`\\{([^}]*)\\}`, 'g'), (all) => all.replace(word, to));
	};
	const same = (code: string) => (code === from ? to : code);
	for (const v of m.variabel) {
		v.kode = same(v.kode);
		if (v.rumus) v.rumus = formula(v.rumus);
		if (v.saring) v.saring = formula(v.saring);
	}
	for (const r of m.roster) r.label_baris = same(r.label_baris);
	for (const q of m.blok.flatMap((b) => b.pertanyaan)) {
		q.variabel = same(q.variabel);
		if (q.tampil_bila) q.tampil_bila = formula(q.tampil_bila);
		inText(q.teks.wawancara);
		if (q.teks.mandiri) inText(q.teks.mandiri);
	}
	for (const r of m.rule) {
		r.pada = same(r.pada);
		r.bila = formula(r.bila);
		inText(r.pesan);
	}
	for (const u of m.uji) {
		for (const isi of u.isi) for (const pair of isi.nilai) pair[0] = same(pair[0]);
		for (const h of u.harap) {
			if ('pertanyaan' in h) h.pertanyaan.variabel = same(h.pertanyaan.variabel);
			if ('nilai' in h) h.nilai.variabel = same(h.nilai.variabel);
		}
	}
}

/** Membuang rujukan skenario uji ke pertanyaan, daftar, atau aturan yang sudah tidak ada. */
export function tidyScenarios(m: ModelLengkap) {
	const variable = (code: string) => m.variabel.some((v) => v.kode === code);
	const row = (baris?: BarisUji) => !baris || m.roster.some((r) => r.kode === baris.roster);
	for (const u of m.uji) {
		u.isi = u.isi.filter((isi) => row(isi.baris));
		for (const isi of u.isi) isi.nilai = isi.nilai.filter(([code]) => variable(code));
		u.isi = u.isi.filter((isi) => isi.baris || isi.nilai.length);
		u.harap = u.harap.filter((h) => {
			if (!row(h.baris)) return false;
			if ('rule' in h) return m.rule.some((r) => r.kode === h.rule.kode);
			return variable('nilai' in h ? h.nilai.variabel : h.pertanyaan.variabel);
		});
	}
	m.uji = m.uji.filter((u) => u.harap.length);
}

/** Skenario uji dari isian pratinjau: jawabannya, dan aturan mana yang muncul. */
export function scenario(m: ModelLengkap, name: string, isian: Isian, view: Tampilan): Uji {
	const byId = new Map(m.variabel.map((v) => [v.id, v]));
	const position = (key: string): BarisUji | undefined => {
		for (const r of m.roster) {
			const urutan = isian.baris[r.id]?.findIndex((x) => x.kunci === key) ?? -1;
			if (urutan >= 0) return { roster: r.kode, urutan };
		}
	};
	const values = (nilai: Isian['nilai']) =>
		Object.entries(nilai).flatMap(([id, answer]): [string, NilaiUji][] => {
			const v = byId.get(id);
			if (!v) return [];
			if ('status' in answer) return [[v.kode, { status: answer.status }]];
			const isi = answer.isi;
			if (typeof isi === 'number') return [[v.kode, { angka: isi }]];
			if (Array.isArray(isi)) return [[v.kode, { ganda: isi }]];
			if (typeof isi !== 'string') return [];
			if (v.tipe !== 'rujukan') return [[v.kode, { teks: isi }]];
			const baris = position(isi);
			return baris ? [[v.kode, { baris }]] : [];
		});
	const fired = view.pesan.map((p) => ({ kode: p.rule, baris: p.baris ? position(p.baris) : undefined }));
	const quiet = m.rule.filter((r) => r.waktu !== 'server' && !fired.some((f) => f.kode === r.kode));
	return {
		nama: name,
		isi: [
			...(Object.keys(isian.nilai).length ? [{ nilai: values(isian.nilai) }] : []),
			...m.roster.flatMap((r) => (isian.baris[r.id] ?? []).map((row, urutan) => ({ baris: { roster: r.kode, urutan }, nilai: values(row.nilai) })))
		],
		harap: [
			...fired.map((f) => ({ rule: { kode: f.kode, muncul: true }, ...(f.baris && { baris: f.baris }) })),
			...quiet.map((r) => ({ rule: { kode: r.kode, muncul: false } }))
		]
	};
}
