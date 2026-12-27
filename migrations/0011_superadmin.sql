-- Superadmin memiliki semua peran, tanpa batasan kegiatan atau wilayah.
ALTER TABLE iam.role_grant DROP CONSTRAINT role_grant_role_check;
ALTER TABLE iam.role_grant ADD CONSTRAINT role_grant_role_check CHECK (role IN (
    'superadmin', 'admin_sistem', 'manajer_kegiatan', 'perancang_kuesioner',
    'metodolog', 'pengawas', 'petugas', 'analis'
));
