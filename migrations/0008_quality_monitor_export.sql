CREATE SCHEMA quality;

CREATE TABLE quality.review (
    id uuid PRIMARY KEY,
    response_id uuid NOT NULL,
    decision text NOT NULL CHECK (decision IN ('disetujui', 'dikembalikan')),
    note text NOT NULL DEFAULT '',
    reviewer uuid NOT NULL,
    at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX review_response ON quality.review (response_id, at);

-- Catatan menunjuk pertanyaan dan baris roster. Isinya bisa mengutip jawaban, jadi dienkripsi.
CREATE TABLE quality.review_note (
    id uuid PRIMARY KEY,
    response_id uuid NOT NULL,
    variable_id text NOT NULL,
    row_key text,
    body bytea NOT NULL,
    author uuid NOT NULL,
    at timestamptz NOT NULL DEFAULT now(),
    resolved_at timestamptz
);
CREATE INDEX review_note_response ON quality.review_note (response_id, at);

CREATE TABLE quality.quality_flag (
    id uuid PRIMARY KEY,
    response_id uuid NOT NULL,
    stage_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('rule', 'jarak', 'cepat', 'tidak_tahu', 'ulang_berbeda')),
    detail text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    closed_by uuid,
    closed_at timestamptz
);
CREATE INDEX quality_flag_response ON quality.quality_flag (response_id);
CREATE INDEX quality_flag_open ON quality.quality_flag (stage_id) WHERE closed_at IS NULL;

CREATE TABLE quality.reinterview (
    origin_id uuid PRIMARY KEY,
    repeat_id uuid NOT NULL UNIQUE,
    stage_id uuid NOT NULL,
    seed text NOT NULL,
    requested_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    compared integer,
    matched integer,
    differences text[],
    compared_at timestamptz
);
CREATE INDEX reinterview_stage ON quality.reinterview (stage_id);

-- Pola isian per petugas, dihitung worker.
CREATE TABLE quality.pattern (
    stage_id uuid NOT NULL,
    user_id uuid NOT NULL,
    documents integer NOT NULL,
    uniformity double precision NOT NULL,
    unknown_share double precision NOT NULL,
    unusual boolean NOT NULL,
    PRIMARY KEY (stage_id, user_id)
);

CREATE SCHEMA monitor;

-- Rekap per wilayah dan petugas. Dasbor membaca ini, bukan tabel isian.
CREATE TABLE monitor.stage_summary (
    stage_id uuid PRIMARY KEY,
    computed_at timestamptz NOT NULL,
    rows jsonb NOT NULL
);

CREATE SCHEMA export;

CREATE TABLE export.job (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    campaign_id uuid NOT NULL,
    stage_id uuid NOT NULL,
    format text NOT NULL CHECK (format IN ('csv', 'parquet', 'stata', 'spss')),
    level text NOT NULL CHECK (level IN ('umum', 'terbatas', 'rahasia')),
    -- Variabel yang bersama-sama bisa mengenali orang, untuk pemeriksaan risiko.
    quasi text[] NOT NULL DEFAULT '{}',
    purpose text NOT NULL DEFAULT '',
    status text NOT NULL CHECK (status IN (
        'menunggu_izin', 'ditolak', 'antre', 'diproses', 'selesai', 'gagal'
    )),
    requested_by uuid NOT NULL,
    requested_at timestamptz NOT NULL DEFAULT now(),
    decided_by uuid,
    started_at timestamptz,
    finished_at timestamptz,
    documents integer,
    suppressed integer,
    error text NOT NULL DEFAULT '',
    -- Berkas zip terenkripsi; dihapus setelah tujuh hari.
    content bytea
);
CREATE INDEX job_campaign ON export.job (campaign_id, requested_at DESC);
CREATE INDEX job_queue ON export.job (requested_at) WHERE status IN ('antre', 'diproses');
