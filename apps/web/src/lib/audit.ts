const LABELS: Record<string, string> = {
	'POST /v1/auth/logout': 'Keluar',
	'POST /v1/auth/password': 'Mengganti kata sandi',
	'POST /v1/auth/two-factor/enable': 'Mengaktifkan dua faktor',
	'POST /v1/auth/two-factor/disable': 'Mematikan dua faktor',
	'PUT /v1/organization': 'Mengubah pengaturan organisasi',
	'POST /v1/users': 'Membuat pengguna',
	'PUT /v1/users/{id}': 'Mengubah pengguna',
	'POST /v1/users/{id}/password': 'Mengatur ulang kata sandi',
	'PUT /v1/users/{id}/scopes': 'Mengubah cakupan akses',
	'POST /v1/forms': 'Membuat kuesioner',
	'POST /v1/forms/{id}/versions/{number}/publish': 'Menerbitkan kuesioner',
	'POST /v1/regions/import': 'Mengunggah wilayah',
	'POST /v1/regions/areas': 'Mengunggah batas wilayah',
	'POST /v1/campaigns': 'Membuat kegiatan',
	'PUT /v1/campaigns/{id}': 'Mengubah kegiatan',
	'PUT /v1/campaigns/{id}/status': 'Mengubah status kegiatan',
	'POST /v1/campaigns/{id}/units': 'Mengunggah unit',
	'POST /v1/campaigns/{id}/frames': 'Membekukan kerangka',
	'POST /v1/campaigns/{id}/samples': 'Menarik sampel',
	'POST /v1/campaigns/{id}/exports': 'Meminta ekspor',
	'POST /v1/campaigns/{id}/exports/{job}/decision': 'Memutuskan izin ekspor',
	'POST /v1/stages/{id}/assignments': 'Membagi tugas',
	'POST /v1/stages/{id}/assignments/transfer': 'Mengalihkan tugas',
	'POST /v1/stages/{id}/invitations': 'Membuat undangan',
	'POST /v1/stages/{id}/invitations/email': 'Mengirim undangan lewat email',
	'POST /v1/responses/{id}/submit': 'Mengirim isian',
	'POST /v1/responses/{id}/review': 'Memeriksa isian',
	'POST /v1/workers': 'Menambah petugas',
	'POST /v1/workers/{id}/account': 'Membuat akun petugas'
};

/** Tindakan yang belum punya nama ditampilkan apa adanya, supaya tidak ada yang tersembunyi. */
export const actionLabel = (action: string) =>
	LABELS[action] ?? (/^[A-Z]+ \//.test(action) ? action : action.charAt(0).toUpperCase() + action.slice(1));
