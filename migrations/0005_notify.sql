CREATE SCHEMA notify;

CREATE TABLE notify.audit_log (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    org_id uuid NOT NULL,
    user_id uuid NOT NULL,
    at timestamptz NOT NULL DEFAULT now(),
    action text NOT NULL,
    target text NOT NULL,
    detail jsonb NOT NULL DEFAULT '{}'
);
CREATE INDEX audit_log_org ON notify.audit_log (org_id, id DESC);

CREATE FUNCTION notify.reject_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'catatan audit hanya bisa ditambah';
END $$;
CREATE TRIGGER audit_log_append_only BEFORE UPDATE OR DELETE ON notify.audit_log
    FOR EACH ROW EXECUTE FUNCTION notify.reject_change();
CREATE TRIGGER audit_log_no_truncate BEFORE TRUNCATE ON notify.audit_log
    FOR EACH STATEMENT EXECUTE FUNCTION notify.reject_change();

-- Antrean surel, dikirim oleh agora-worker. Alamat dan isinya dienkripsi.
CREATE TABLE notify.notification (
    id uuid PRIMARY KEY,
    org_id uuid NOT NULL,
    subject text NOT NULL,
    recipient bytea NOT NULL,
    body bytea NOT NULL,
    status text NOT NULL DEFAULT 'menunggu' CHECK (status IN ('menunggu', 'terkirim', 'gagal')),
    attempts integer NOT NULL DEFAULT 0,
    next_try_at timestamptz NOT NULL DEFAULT now(),
    error text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    sent_at timestamptz
);
CREATE INDEX notification_queue ON notify.notification (next_try_at) WHERE status = 'menunggu';
