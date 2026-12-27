CREATE SCHEMA response;

CREATE TABLE response.response (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    campaign_id uuid NOT NULL,
    stage_id uuid NOT NULL,
    form_id uuid NOT NULL,
    form_version integer NOT NULL,
    unit_id uuid,
    -- 'utama' atau 'ulang' (wawancara ulang untuk memeriksa mutu).
    kind text NOT NULL DEFAULT 'utama' CHECK (kind IN ('utama', 'ulang')),
    region_code text NOT NULL DEFAULT '',
    status text NOT NULL DEFAULT 'ditugaskan' CHECK (status IN (
        'ditugaskan', 'dikerjakan', 'terkirim', 'dikembalikan', 'disetujui', 'final', 'tanpa_respons'
    )),
    channel text NOT NULL CHECK (channel IN ('petugas', 'tautan_unik', 'tautan_generik')),
    -- Petugas pemegang dokumen; hanya satu pada satu waktu.
    holder uuid,
    -- Isian dari tautan generik yang belum cocok dengan unit tidak ikut estimasi.
    counted boolean NOT NULL DEFAULT true,
    outcome text,
    seq bigint NOT NULL DEFAULT 0,
    active_seconds integer NOT NULL DEFAULT 0,
    last_event_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    started_at timestamptz,
    submitted_at timestamptz,
    decided_at timestamptz,
    updated_at timestamptz NOT NULL DEFAULT now(),
    -- Tautan yang dipakai responden, bila ada.
    link_id uuid,
    -- Kode pribadi responden untuk melanjutkan; hanya hash berkunci.
    resume_hash bytea UNIQUE,
    -- Sudah memuat jawaban rahasia, sehingga membuka lagi perlu kode pribadi.
    sensitive boolean NOT NULL DEFAULT false
);
-- Satu dokumen per unit per tahap, apa pun cara pengisiannya.
CREATE UNIQUE INDEX response_unit ON response.response (stage_id, unit_id, kind) WHERE unit_id IS NOT NULL;
CREATE INDEX response_list ON response.response (stage_id, status, updated_at DESC);
CREATE INDEX response_holder ON response.response (holder, status);

-- Riwayat yang hanya bertambah. Isinya dienkripsi seluruhnya karena bisa memuat identitas.
CREATE TABLE response.response_event (
    campaign_id uuid NOT NULL,
    response_id uuid NOT NULL,
    id uuid NOT NULL,
    seq bigint NOT NULL,
    author_kind text NOT NULL CHECK (author_kind IN ('petugas', 'responden', 'pengawas')),
    author_id uuid NOT NULL,
    client_at timestamptz NOT NULL,
    received_at timestamptz NOT NULL DEFAULT now(),
    payload bytea NOT NULL,
    PRIMARY KEY (campaign_id, response_id, id)
) PARTITION BY LIST (campaign_id);

CREATE TABLE response.response_snapshot (
    response_id uuid PRIMARY KEY REFERENCES response.response (id) ON DELETE CASCADE,
    seq bigint NOT NULL,
    content bytea NOT NULL
);

CREATE TABLE response.status_change (
    response_id uuid NOT NULL REFERENCES response.response (id) ON DELETE CASCADE,
    at timestamptz NOT NULL DEFAULT clock_timestamp(),
    from_status text NOT NULL,
    to_status text NOT NULL,
    author_kind text NOT NULL,
    author_id uuid,
    reason text NOT NULL DEFAULT ''
);
CREATE INDEX status_change_response ON response.status_change (response_id, at);

CREATE TABLE response.visit (
    id uuid PRIMARY KEY,
    response_id uuid NOT NULL REFERENCES response.response (id) ON DELETE CASCADE,
    at timestamptz NOT NULL DEFAULT now(),
    outcome text NOT NULL CHECK (outcome IN ('janji_ulang', 'tidak_ditemukan', 'menolak', 'pindah', 'lainnya')),
    note text NOT NULL DEFAULT '',
    user_id uuid NOT NULL
);
CREATE INDEX visit_response ON response.visit (response_id, at);

-- Hash berkunci dari jawaban yang diperiksa dengan ganda(...).
CREATE TABLE response.blind_index (
    stage_id uuid NOT NULL,
    variable_id text NOT NULL,
    hash bytea NOT NULL,
    response_id uuid NOT NULL REFERENCES response.response (id) ON DELETE CASCADE,
    row_key text NOT NULL DEFAULT '',
    PRIMARY KEY (response_id, variable_id, row_key)
);
CREATE INDEX blind_index_hash ON response.blind_index (stage_id, variable_id, hash);

CREATE TABLE response.media (
    id uuid PRIMARY KEY,
    response_id uuid NOT NULL REFERENCES response.response (id) ON DELETE CASCADE,
    mime text NOT NULL,
    size integer NOT NULL,
    digest bytea NOT NULL,
    content bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX media_response ON response.media (response_id);

-- Tautan dan kode akses diturunkan dari kunci server, jadi yang disimpan hanya hash-nya.
CREATE TABLE response.access_link (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    campaign_id uuid NOT NULL,
    stage_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('unik', 'generik')),
    label text NOT NULL DEFAULT '',
    unit_id uuid,
    region_code text NOT NULL DEFAULT '',
    generation integer NOT NULL DEFAULT 1,
    token_hash bytea NOT NULL UNIQUE,
    code_hash bytea UNIQUE,
    expires_at timestamptz NOT NULL,
    quota integer CHECK (quota > 0),
    used integer NOT NULL DEFAULT 0,
    verification text NOT NULL DEFAULT 'tanpa' CHECK (verification IN ('tanpa', 'email', 'kode_wilayah')),
    revoked_at timestamptz,
    opened_at timestamptz,
    reminded_at timestamptz,
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX access_link_unit ON response.access_link (stage_id, unit_id) WHERE unit_id IS NOT NULL;
CREATE INDEX access_link_stage ON response.access_link (stage_id, kind, created_at);

CREATE TABLE response.respondent_session (
    id uuid PRIMARY KEY,
    token_hash bytea NOT NULL UNIQUE,
    response_id uuid NOT NULL REFERENCES response.response (id) ON DELETE CASCADE,
    link_id uuid NOT NULL REFERENCES response.access_link (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);
CREATE INDEX respondent_session_response ON response.respondent_session (response_id);

CREATE TABLE response.email_check (
    id uuid PRIMARY KEY,
    link_id uuid NOT NULL REFERENCES response.access_link (id) ON DELETE CASCADE,
    email_hash bytea NOT NULL,
    code_hash bytea NOT NULL,
    attempts integer NOT NULL DEFAULT 0,
    expires_at timestamptz NOT NULL
);

-- Isian generik yang menunggu dicocokkan dengan unit.
CREATE TABLE response.match_candidate (
    response_id uuid PRIMARY KEY REFERENCES response.response (id) ON DELETE CASCADE,
    stage_id uuid NOT NULL,
    region_code text NOT NULL,
    identity bytea NOT NULL,
    match_key bytea NOT NULL,
    status text NOT NULL DEFAULT 'menunggu' CHECK (status IN ('menunggu', 'dicocokkan', 'terpisah')),
    decided_by uuid,
    decided_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX match_candidate_stage ON response.match_candidate (stage_id, status, created_at);

CREATE TABLE response.rate (
    key bytea PRIMARY KEY,
    hits integer NOT NULL,
    window_start timestamptz NOT NULL
);
