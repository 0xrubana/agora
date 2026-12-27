CREATE SCHEMA iam;

CREATE TABLE iam.org (
    id uuid PRIMARY KEY,
    name text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE iam.user_account (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL REFERENCES iam.org (id),
    -- Selalu huruf kecil; dinormalkan di aplikasi.
    email text NOT NULL UNIQUE CHECK (email = lower(email)),
    name text NOT NULL,
    password_hash text NOT NULL,
    must_change_password boolean NOT NULL DEFAULT true,
    active boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX user_account_org_name ON iam.user_account (org_id, name, id);

-- Cakupan kegiatan dan wilayah ditambahkan bersama M02 dan M03.
CREATE TABLE iam.role_grant (
    user_id uuid NOT NULL REFERENCES iam.user_account (id) ON DELETE CASCADE,
    role text NOT NULL CHECK (role IN (
        'admin_sistem', 'manajer_kegiatan', 'perancang_kuesioner',
        'metodolog', 'pengawas', 'petugas', 'analis'
    )),
    PRIMARY KEY (user_id, role)
);

-- Hanya hash token yang disimpan.
CREATE TABLE iam.session (
    token_hash bytea PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES iam.user_account (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);

CREATE INDEX session_user_id ON iam.session (user_id);
CREATE INDEX session_expires_at ON iam.session (expires_at);

-- Dicatat per email, terdaftar atau tidak, supaya pembatasan tidak membocorkan akun yang ada.
CREATE TABLE iam.login_attempt (
    email text PRIMARY KEY,
    attempts integer NOT NULL,
    window_start timestamptz NOT NULL
);
