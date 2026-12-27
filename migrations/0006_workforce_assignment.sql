CREATE SCHEMA workforce;

-- Data petugas terpisah dari akun masuk.
CREATE TABLE workforce.worker (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    user_id uuid UNIQUE,
    code text NOT NULL,
    name text NOT NULL,
    phone text NOT NULL DEFAULT '',
    email text NOT NULL DEFAULT '',
    region_code text NOT NULL DEFAULT '',
    active boolean NOT NULL DEFAULT true,
    notes text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (org_id, code)
);

-- Keikutsertaan di satu kegiatan, dari calon sampai selesai.
CREATE TABLE workforce.engagement (
    campaign_id uuid NOT NULL,
    worker_id uuid NOT NULL REFERENCES workforce.worker (id),
    role text NOT NULL CHECK (role IN ('petugas', 'pengawas')),
    status text NOT NULL CHECK (status IN ('calon', 'diterima', 'ditolak', 'berhenti')),
    contract_no text NOT NULL DEFAULT '',
    letter_no text NOT NULL DEFAULT '',
    letter_until date,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (campaign_id, worker_id)
);

CREATE TABLE workforce.training_result (
    campaign_id uuid NOT NULL,
    worker_id uuid NOT NULL REFERENCES workforce.worker (id),
    title text NOT NULL,
    score double precision NOT NULL,
    passed boolean NOT NULL,
    PRIMARY KEY (campaign_id, worker_id, title)
);

CREATE TABLE workforce.team (
    id uuid PRIMARY KEY,
    campaign_id uuid NOT NULL,
    name text NOT NULL,
    supervisor_id uuid NOT NULL REFERENCES workforce.worker (id),
    max_members integer NOT NULL DEFAULT 5 CHECK (max_members BETWEEN 1 AND 100),
    UNIQUE (campaign_id, name)
);
CREATE TABLE workforce.team_member (
    campaign_id uuid NOT NULL,
    worker_id uuid NOT NULL REFERENCES workforce.worker (id),
    team_id uuid NOT NULL REFERENCES workforce.team (id) ON DELETE CASCADE,
    PRIMARY KEY (campaign_id, worker_id)
);

CREATE SCHEMA assignment;

-- Unit: `response_id`. Blok sensus untuk listing: `region_code`.
CREATE TABLE assignment.assignment (
    id uuid PRIMARY KEY,
    campaign_id uuid NOT NULL,
    stage_id uuid NOT NULL,
    response_id uuid,
    region_code text NOT NULL,
    user_id uuid NOT NULL,
    deadline date,
    assigned_by uuid NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX assignment_response ON assignment.assignment (response_id) WHERE response_id IS NOT NULL;
CREATE UNIQUE INDEX assignment_block ON assignment.assignment (stage_id, region_code) WHERE response_id IS NULL;
CREATE INDEX assignment_user ON assignment.assignment (user_id, stage_id);

CREATE TABLE assignment.assignment_history (
    assignment_id uuid NOT NULL,
    at timestamptz NOT NULL DEFAULT now(),
    from_user uuid,
    to_user uuid NOT NULL,
    by_user uuid NOT NULL,
    reason text NOT NULL DEFAULT ''
);
CREATE INDEX assignment_history_id ON assignment.assignment_history (assignment_id, at);
