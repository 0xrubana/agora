ALTER TABLE iam.org ADD COLUMN require_two_factor boolean NOT NULL DEFAULT false;

ALTER TABLE iam.user_account
    -- Terenkripsi. Terisi sejak pendaftaran dimulai, tetapi baru berlaku setelah totp_enabled.
    ADD COLUMN totp_secret bytea,
    ADD COLUMN totp_enabled boolean NOT NULL DEFAULT false,
    -- Langkah waktu kode terakhir, supaya satu kode hanya berlaku sekali.
    ADD COLUMN totp_last_step bigint NOT NULL DEFAULT 0;

-- Sesi yang kodenya belum diperiksa hanya bisa dipakai untuk memasukkan kode.
ALTER TABLE iam.session ADD COLUMN verified boolean NOT NULL DEFAULT true;

CREATE TABLE iam.recovery_code (
    user_id uuid NOT NULL REFERENCES iam.user_account (id) ON DELETE CASCADE,
    code_hash bytea NOT NULL,
    PRIMARY KEY (user_id, code_hash)
);
