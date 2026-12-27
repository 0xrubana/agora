// Bentuk JSON dari crates/agora-form. Ubah bersama model.rs, eval.rs, dan view.rs.

export type Teks = Record<string, string>;
export type Tingkat = 'galat' | 'peringatan' | 'info';
export type Mode = 'wawancara' | 'mandiri';

export type Masalah = { tingkat: Tingkat; pesan: string; baris: number; dari: number; sampai: number };
export type HasilUji = { nama: string; lulus: boolean; masalah: string[] };

export type Variabel = {
	id: string;
	kode: string;
	label: Teks;
	roster?: string;
	tipe:
		| 'teks'
		| 'bulat'
		| 'desimal'
		| 'tanggal'
		| 'pilihan'
		| 'pilihan_ganda'
		| 'rujukan'
		| 'lokasi'
		| 'foto'
		| 'audio'
		| 'tanda_tangan'
		| 'berkas';
	daftar_kode?: string;
	satuan?: string;
	status_khusus?: string[];
	kerahasiaan: 'umum' | 'terbatas' | 'rahasia';
	konsep?: Teks;
	rumus?: string;
};

export type Model = {
	kode: string;
	versi: number;
	bahasa: string;
	judul: Teks;
	daftar_kode: { kode: string; pilihan: { kode: number; label: Teks }[] }[];
	status: { kode: string; label: Teks }[];
	roster: { id: string; kode: string; label: Teks; label_baris: string; konsep?: Teks }[];
	variabel: Variabel[];
	blok: { id: string; kode: string; judul: Teks; roster?: string; cara?: 'daftar_baris' | 'tiap_baris' }[];
};

export type Laporan = { masalah: Masalah[]; uji: HasilUji[]; siap_terbit: boolean; model: Model | null };

export type Jawaban = { isi: unknown } | { status: string };
export type Nilai = Record<string, Jawaban>;
export type Isian = {
	nilai: Nilai;
	baris: Record<string, { kunci: string; nilai: Nilai }[]>;
	alasan: Record<string, string>;
};

/** Satu perubahan pada isian; dikirim ke server sebagai peristiwa. */
export type Perubahan =
	| { jenis: 'jawab'; roster: string | null; baris: string | null; variabel: string; jawaban: Jawaban | null }
	| { jenis: 'tambah_baris'; roster: string; baris: string }
	| { jenis: 'hapus_baris'; roster: string; baris: string }
	| { jenis: 'alasan'; kunci: string; teks: string };

/** Tempat menyimpan foto dan berkas. `save` mengembalikan pesan galat, atau null. */
export type MediaStore = { save: (id: string, file: Blob) => Promise<string | null>; url: (id: string) => string };

export type Posisi = { mode: Mode; blok: number; baris: string | null };

export type Pesan = {
	kunci: string;
	rule: string;
	tingkat: Tingkat;
	waktu: 'mengisi' | 'kirim';
	teks: string;
	pada: string;
	baris: string | null;
	label_baris: string | null;
	blok: number | null;
	minta_alasan: boolean;
};

export type PertanyaanTampil = {
	id: string;
	teks: string;
	wajib: boolean;
	opsi?: { kunci: string; label: string }[];
};

export type Tampilan = {
	blok: { kurang: number; terjawab: number; galat: number }[];
	aktif: {
		blok: number;
		baris: { kunci: string; label: string; kurang: number; galat: number }[];
		kunci: string | null;
		pertanyaan: PertanyaanTampil[];
	} | null;
	pesan: Pesan[];
	hitungan: { id: string; nilai: string | null }[];
	terjawab: number;
	kurang: number;
	bisa_kirim: boolean;
};

// Bentuk kanonik lengkap, untuk perancang kuesioner. Rumus ditulis sebagai teks.

export type VariabelLengkap = Omit<Variabel, 'kerahasiaan'> & {
	kerahasiaan: Variabel['kerahasiaan'] | null;
	ke?: string;
	saring?: string;
	kecuali_diri?: boolean;
};
export type Pertanyaan = { variabel: string; teks: { wawancara: Teks; mandiri?: Teks }; wajib: boolean; tampil_bila?: string };
export type BlokLengkap = Model['blok'][number] & { pertanyaan: Pertanyaan[] };
export type Rule = {
	kode: string;
	nama?: string;
	roster?: string;
	tingkat: Tingkat;
	waktu: 'mengisi' | 'kirim' | 'server';
	bila: string;
	pada: string;
	minta_alasan: boolean;
	pesan: Teks;
};
export type BarisUji = { roster: string; urutan: number };
export type NilaiUji = { angka: number } | { teks: string } | { ganda: number[] } | { status: string } | { baris: BarisUji };
export type Harap = { baris?: BarisUji } & (
	| { rule: { kode: string; muncul: boolean } }
	| { pertanyaan: { variabel: string; tampil: boolean } }
	| { nilai: { variabel: string; sama: NilaiUji | null } }
);
export type Uji = { nama: string; isi: { baris?: BarisUji; nilai: [string, NilaiUji][] }[]; harap: Harap[] };
export type ModelLengkap = Omit<Model, 'variabel' | 'blok'> & { variabel: VariabelLengkap[]; blok: BlokLengkap[]; rule: Rule[]; uji: Uji[] };
