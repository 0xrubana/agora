CREATE SCHEMA questionnaire;

-- org_id dan kolom *_by menunjuk modul iam. Tanpa foreign key, karena modul tidak
-- bergantung pada tabel modul lain.
CREATE TABLE questionnaire.form (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    code text NOT NULL,
    title text NOT NULL,
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (org_id, code)
);

CREATE TABLE questionnaire.form_version (
    form_id uuid NOT NULL REFERENCES questionnaire.form (id),
    number integer NOT NULL CHECK (number > 0),
    source text NOT NULL,
    -- Naik setiap kali disimpan, supaya dua orang tidak saling menimpa.
    revision integer NOT NULL DEFAULT 1,
    updated_by uuid NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    -- Diisi saat terbit. content adalah bentuk kanonik, digest adalah SHA-256-nya.
    content text,
    digest text,
    published_by uuid,
    published_at timestamptz,
    PRIMARY KEY (form_id, number),
    CHECK (num_nulls(content, digest, published_by, published_at) IN (0, 4))
);

CREATE UNIQUE INDEX form_version_one_draft
    ON questionnaire.form_version (form_id) WHERE published_at IS NULL;

CREATE FUNCTION questionnaire.keep_published() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'versi kuesioner yang sudah terbit tidak bisa diubah';
END;
$$;

CREATE TRIGGER form_version_keep_published
    BEFORE UPDATE OR DELETE ON questionnaire.form_version
    FOR EACH ROW WHEN (OLD.published_at IS NOT NULL)
    EXECUTE FUNCTION questionnaire.keep_published();
