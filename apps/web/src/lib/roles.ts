import type { Schemas } from '@agora/api-client';

export type Role = Schemas['Role'];

export const ROLES: { id: Role; label: string; task: string }[] = [
	{ id: 'superadmin', label: 'Superadmin', task: 'Semua peran, di semua kegiatan dan wilayah' },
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

/** Superadmin memiliki semua peran, jadi menu dan tombolnya mengikuti. */
export const effectiveRoles = (roles: Role[]): Role[] => (roles.includes('superadmin') ? ROLES.map((r) => r.id) : roles);

export const roleNames = (roles: Role[]) => (roles.includes('superadmin') ? 'Superadmin' : roles.map(roleLabel).join(', '));

export const roleLabel = (id: Role) => ROLES.find((r) => r.id === id)?.label ?? id;
