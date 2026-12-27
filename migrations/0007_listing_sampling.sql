CREATE TABLE listing.unit_version (
    unit_id uuid NOT NULL REFERENCES listing.unit (id),
    revision integer NOT NULL,
    size integer NOT NULL,
    active boolean NOT NULL,
    identity bytea NOT NULL,
    changed_by uuid NOT NULL,
    at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (unit_id, revision)
);

-- Kemajuan listing per blok sensus.
CREATE TABLE listing.block (
    stage_id uuid NOT NULL,
    region_code text NOT NULL,
    campaign_id uuid NOT NULL,
    status text NOT NULL CHECK (status IN ('dikerjakan', 'diajukan', 'disahkan', 'dikembalikan')),
    note text NOT NULL DEFAULT '',
    decided_by uuid,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (stage_id, region_code)
);

-- Pasangan yang sudah diputuskan bukan ganda, supaya tidak ditandai lagi.
CREATE TABLE listing.distinct_pair (
    unit_a uuid NOT NULL REFERENCES listing.unit (id),
    unit_b uuid NOT NULL REFERENCES listing.unit (id),
    decided_by uuid NOT NULL,
    PRIMARY KEY (unit_a, unit_b),
    CHECK (unit_a < unit_b)
);

-- Kerangka beku. Perubahan listing sesudahnya hanya masuk ke versi berikutnya.
CREATE TABLE listing.frame (
    id uuid PRIMARY KEY,
    campaign_id uuid NOT NULL,
    version integer NOT NULL,
    units integer NOT NULL,
    digest text NOT NULL,
    frozen_by uuid NOT NULL,
    frozen_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (campaign_id, version)
);
CREATE TABLE listing.frame_unit (
    frame_id uuid NOT NULL REFERENCES listing.frame (id),
    position integer NOT NULL,
    unit_id uuid NOT NULL REFERENCES listing.unit (id),
    revision integer NOT NULL,
    code text NOT NULL,
    region_code text NOT NULL,
    stratum text NOT NULL,
    size integer NOT NULL,
    PRIMARY KEY (frame_id, position)
);
CREATE FUNCTION listing.reject_frame_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'kerangka yang sudah dibekukan tidak bisa diubah';
END $$;
CREATE TRIGGER frame_unit_frozen BEFORE UPDATE OR DELETE ON listing.frame_unit
    FOR EACH ROW EXECUTE FUNCTION listing.reject_frame_change();

CREATE SCHEMA sample;

CREATE TABLE sample.sample_draw (
    id uuid PRIMARY KEY,
    campaign_id uuid NOT NULL,
    name text NOT NULL,
    -- 'blok' untuk tahap pertama, 'unit' untuk unit pendataan.
    target text NOT NULL CHECK (target IN ('blok', 'unit')),
    method text NOT NULL CHECK (method IN (
        'acak', 'sistematik', 'berstrata', 'pps_sistematik', 'dua_tahap'
    )),
    frame_id uuid,
    -- Penarikan blok yang menjadi tahap pertama.
    parent_id uuid REFERENCES sample.sample_draw (id),
    params jsonb NOT NULL,
    -- Bilangan 64 bit sebagai teks, supaya tidak terpotong di JavaScript.
    seed text NOT NULL,
    algorithm text NOT NULL,
    drawn_by uuid NOT NULL,
    drawn_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sample_draw_campaign ON sample.sample_draw (campaign_id, drawn_at);

CREATE TABLE sample.sample_unit (
    draw_id uuid NOT NULL REFERENCES sample.sample_draw (id),
    position integer NOT NULL,
    unit_id uuid,
    code text NOT NULL,
    region_code text NOT NULL,
    stratum text NOT NULL,
    status text NOT NULL CHECK (status IN ('terpilih', 'cadangan', 'diganti')),
    probability double precision NOT NULL CHECK (probability > 0 AND probability <= 1),
    PRIMARY KEY (draw_id, position)
);
CREATE INDEX sample_unit_unit ON sample.sample_unit (unit_id);

CREATE TABLE sample.replacement (
    id uuid PRIMARY KEY,
    draw_id uuid NOT NULL,
    position integer NOT NULL,
    reason text NOT NULL,
    requested_by uuid NOT NULL,
    requested_at timestamptz NOT NULL DEFAULT now(),
    status text NOT NULL DEFAULT 'menunggu' CHECK (status IN ('menunggu', 'disetujui', 'ditolak')),
    new_position integer,
    decided_by uuid,
    decided_at timestamptz,
    FOREIGN KEY (draw_id, position) REFERENCES sample.sample_unit (draw_id, position)
);
CREATE UNIQUE INDEX replacement_open ON sample.replacement (draw_id, position) WHERE status = 'menunggu';

-- Tahap pendataan yang memakai hasil penarikan; tanpa baris berarti semua unit didata.
CREATE TABLE sample.stage_draw (
    stage_id uuid PRIMARY KEY,
    draw_id uuid NOT NULL REFERENCES sample.sample_draw (id)
);
