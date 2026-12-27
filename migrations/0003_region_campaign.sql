CREATE EXTENSION IF NOT EXISTS postgis;

-- Cakupan peran. Tanpa baris berarti peran berlaku untuk semua kegiatan dan wilayah.
CREATE TABLE iam.scope (
    user_id uuid NOT NULL REFERENCES iam.user_account (id) ON DELETE CASCADE,
    role text NOT NULL,
    campaign_id uuid,
    -- Awalan kode wilayah; kosong berarti semua wilayah.
    region_code text NOT NULL DEFAULT '',
    UNIQUE NULLS NOT DISTINCT (user_id, role, campaign_id, region_code)
);

CREATE SCHEMA region;

-- Satu baris per masa berlaku. Pemekaran menutup baris lama dan menambah baris baru.
CREATE TABLE region.region (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    code text NOT NULL CHECK (code ~ '^[0-9A-Za-z.-]{1,32}$'),
    name text NOT NULL,
    level text NOT NULL CHECK (level IN (
        'provinsi', 'kabupaten', 'kecamatan', 'desa', 'sls', 'blok_sensus'
    )),
    parent_code text,
    -- Untuk blok sensus: strata dan perkiraan jumlah unit, dasar penarikan sampel blok.
    stratum text NOT NULL DEFAULT '',
    size integer CHECK (size >= 0),
    valid_from date NOT NULL,
    -- Tidak termasuk hari ini; NULL berarti masih berlaku.
    valid_to date CHECK (valid_to > valid_from),
    area geometry (MultiPolygon, 4326),
    UNIQUE (org_id, code, valid_from)
);
CREATE UNIQUE INDEX region_current ON region.region (org_id, code) WHERE valid_to IS NULL;
CREATE INDEX region_parent ON region.region (org_id, parent_code) WHERE valid_to IS NULL;

CREATE TABLE region.reference_list (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    code text NOT NULL,
    title text NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (org_id, code)
);
CREATE TABLE region.reference_item (
    list_id uuid NOT NULL REFERENCES region.reference_list (id) ON DELETE CASCADE,
    code text NOT NULL,
    label text NOT NULL,
    position integer NOT NULL,
    PRIMARY KEY (list_id, code)
);

CREATE SCHEMA campaign;

CREATE TABLE campaign.campaign (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    code text NOT NULL,
    name text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('survei', 'sensus')),
    status text NOT NULL DEFAULT 'persiapan' CHECK (status IN ('persiapan', 'berjalan', 'ditutup')),
    notes text NOT NULL DEFAULT '',
    starts_on date NOT NULL,
    ends_on date NOT NULL CHECK (ends_on >= starts_on),
    -- Awalan kode wilayah kerja; kosong berarti semua.
    regions text[] NOT NULL DEFAULT '{}',
    thresholds jsonb NOT NULL DEFAULT '{}',
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (org_id, code)
);

CREATE TABLE campaign.stage (
    id uuid PRIMARY KEY,
    campaign_id uuid NOT NULL REFERENCES campaign.campaign (id) ON DELETE CASCADE,
    position integer NOT NULL,
    kind text NOT NULL CHECK (kind IN ('listing', 'sampling', 'pendataan')),
    name text NOT NULL,
    form_id uuid,
    form_version integer,
    starts_on date NOT NULL,
    ends_on date NOT NULL CHECK (ends_on >= starts_on),
    -- Tahap selesai bila persentase target yang disetujui mencapai angka ini.
    completion_pct integer NOT NULL DEFAULT 100 CHECK (completion_pct BETWEEN 1 AND 100),
    CHECK ((form_id IS NULL) = (form_version IS NULL))
);
CREATE INDEX stage_campaign ON campaign.stage (campaign_id, position);

CREATE TABLE campaign.stage_target (
    stage_id uuid NOT NULL REFERENCES campaign.stage (id) ON DELETE CASCADE,
    region_code text NOT NULL,
    target integer NOT NULL CHECK (target >= 0),
    PRIMARY KEY (stage_id, region_code)
);

CREATE SCHEMA listing;

-- Unit dari daftar unggahan maupun hasil listing. Nama, alamat, kontak, dan titik lokasi
-- hanya ada di `identity`, yang dienkripsi aplikasi.
CREATE TABLE listing.unit (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    campaign_id uuid NOT NULL,
    region_code text NOT NULL,
    code text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('bangunan', 'rumah_tangga', 'usaha', 'orang')),
    parent_id uuid REFERENCES listing.unit (id),
    stratum text NOT NULL DEFAULT '',
    size integer NOT NULL DEFAULT 1 CHECK (size >= 0),
    identity bytea NOT NULL,
    -- Hash berkunci dari wilayah dan nama, untuk mencocokkan tanpa membuka identitas.
    match_key bytea NOT NULL,
    source text NOT NULL CHECK (source IN ('unggahan', 'listing')),
    active boolean NOT NULL DEFAULT true,
    revision integer NOT NULL DEFAULT 1,
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (campaign_id, code)
);
CREATE INDEX unit_region ON listing.unit (campaign_id, region_code, code);
CREATE INDEX unit_match ON listing.unit (campaign_id, match_key);
