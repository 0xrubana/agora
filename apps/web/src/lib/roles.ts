import type { Schemas } from '@agora/api-client';

export type Role = Schemas['Role'];

export const ROLES: { id: Role; label: string; task: string }[] = [
	{ id: 'admin_sistem', label: 'Admin sistem', task: 'Organisasi, akun, dan konfigurasi' },
	{ id: 'manajer_kegiatan', label: 'Manajer kegiatan', task: 'Kegiatan, jadwal, target, alokasi petugas' },
	{ id: 'perancang_kuesioner', label: 'Perancang kuesioner', task: 'Menyusun, menguji, menerbitkan kuesioner' },
	{ id: 'metodolog', label: 'Metodolog', task: 'Kerangka sampel, penarikan sampel, penimbang' },
	{ id: 'pengawas', label: 'Pengawas', task: 'Membagi tugas dan memeriksa dokumen' },
	{ id: 'petugas', label: 'Petugas', task: 'Listing dan wawancara' },
	{ id: 'analis', label: 'Analis', task: 'Mengunduh data yang sudah disetujui' }
];

/** Yang bekerja dengan halaman kegiatan. */
export const CAMPAIGN_ROLES: Role[] = ['manajer_kegiatan', 'metodolog', 'pengawas', 'analis'];

export const roleLabel = (id: Role) => ROLES.find((r) => r.id === id)?.label ?? id;
