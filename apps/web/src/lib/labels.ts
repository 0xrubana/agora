import type { Schemas } from '@agora/api-client';

type Entry = { label: string; tone?: string };
type Of<K extends keyof Schemas> = Schemas[K] extends string ? Record<Schemas[K], Entry> : never;

export const docStatus: Of<'Status'> = {
	ditugaskan: { label: 'Belum dikerjakan' },
	dikerjakan: { label: 'Sedang dikerjakan', tone: 'badge-info' },
	terkirim: { label: 'Menunggu diperiksa', tone: 'badge-notice' },
	dikembalikan: { label: 'Perlu diperbaiki', tone: 'badge-danger' },
	disetujui: { label: 'Disetujui', tone: 'badge-ok' },
	final: { label: 'Final', tone: 'badge-ok' },
	tanpa_respons: { label: 'Tanpa respons' }
};
export const campaignStatus: Of<'CampaignStatus'> = {
	persiapan: { label: 'Persiapan', tone: 'badge-notice' },
	berjalan: { label: 'Berjalan', tone: 'badge-ok' },
	ditutup: { label: 'Ditutup' }
};
export const blockStatus: Of<'BlockStatus'> = {
	belum: { label: 'Belum mulai' },
	dikerjakan: { label: 'Sedang dilisting', tone: 'badge-info' },
	diajukan: { label: 'Menunggu disahkan', tone: 'badge-notice' },
	disahkan: { label: 'Disahkan', tone: 'badge-ok' },
	dikembalikan: { label: 'Perlu diperbaiki', tone: 'badge-danger' }
};
export const stageKind: Of<'StageKind'> = {
	listing: { label: 'Listing' },
	sampling: { label: 'Penarikan sampel' },
	pendataan: { label: 'Pendataan' }
};
export const channel: Of<'Channel'> = {
	petugas: { label: 'Petugas' },
	tautan_unik: { label: 'Undangan' },
	tautan_generik: { label: 'Tautan umum' }
};
export const outcome: Of<'Outcome'> = {
	janji_ulang: { label: 'Janji datang lagi' },
	tidak_ditemukan: { label: 'Tidak ada orang' },
	menolak: { label: 'Menolak diwawancara' },
	pindah: { label: 'Sudah pindah' },
	lainnya: { label: 'Alasan lain' }
};
export const staffRole: Of<'StaffRole'> = { petugas: { label: 'Petugas' }, pengawas: { label: 'Pengawas' } };
export const engagement: Of<'EngagementStatus'> = {
	calon: { label: 'Calon', tone: 'badge-notice' },
	diterima: { label: 'Diterima', tone: 'badge-ok' },
	ditolak: { label: 'Ditolak' },
	berhenti: { label: 'Berhenti' }
};
export const flagKind: Of<'FlagKind'> = {
	rule: { label: 'Aturan server' },
	jarak: { label: 'Lokasi jauh' },
	cepat: { label: 'Terlalu cepat' },
	tidak_tahu: { label: 'Banyak tidak tahu' },
	ulang_berbeda: { label: 'Wawancara ulang berbeda' }
};
export const unitKind: Of<'UnitKind'> = {
	bangunan: { label: 'Bangunan' },
	rumah_tangga: { label: 'Rumah tangga' },
	usaha: { label: 'Usaha' },
	orang: { label: 'Orang' }
};
export const method: Of<'Method'> = {
	acak: { label: 'Acak sederhana' },
	sistematik: { label: 'Sistematik' },
	berstrata: { label: 'Acak berstrata' },
	pps_sistematik: { label: 'PPS sistematik' },
	dua_tahap: { label: 'Dua tahap' }
};
export const pickStatus: Of<'PickStatus'> = {
	terpilih: { label: 'Terpilih', tone: 'badge-ok' },
	cadangan: { label: 'Cadangan' },
	diganti: { label: 'Diganti', tone: 'badge-notice' }
};
export const jobStatus: Of<'JobStatus'> = {
	menunggu_izin: { label: 'Menunggu izin', tone: 'badge-notice' },
	ditolak: { label: 'Ditolak' },
	antre: { label: 'Antre', tone: 'badge-info' },
	diproses: { label: 'Sedang dibuat', tone: 'badge-info' },
	selesai: { label: 'Siap diunduh', tone: 'badge-ok' },
	gagal: { label: 'Gagal', tone: 'badge-danger' }
};
export const level: Record<Schemas['ExportRequest']['level'], Entry> = {
	umum: { label: 'Umum' },
	terbatas: { label: 'Terbatas', tone: 'badge-notice' },
	rahasia: { label: 'Rahasia', tone: 'badge-danger' }
};
export const format: Record<Schemas['ExportRequest']['format'], string> = {
	csv: 'CSV',
	parquet: 'Parquet',
	stata: 'Stata',
	spss: 'SPSS'
};
export const verification: Of<'Verification'> = {
	tanpa: { label: 'Tanpa verifikasi' },
	email: { label: 'Kode lewat email' },
	kode_wilayah: { label: 'Kode wilayah' }
};
export const regionLevel: Record<string, string> = {
	negara: 'Negara',
	provinsi: 'Provinsi',
	kabupaten: 'Kabupaten/kota',
	kecamatan: 'Kecamatan',
	desa: 'Desa/kelurahan',
	blok_sensus: 'Blok sensus',
	bangunan: 'Bangunan'
};
