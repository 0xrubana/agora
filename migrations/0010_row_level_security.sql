-- Lapisan kedua pemisah organisasi. Kueri tetap menyaring org_id sendiri; kebijakan di sini
-- menahan data organisasi lain bila ada kueri yang lupa.
--
-- Aplikasi memakai peran agora_app, yang tunduk pada kebijakan ini. Setiap koneksi menyetel
-- agora.org: id organisasi, atau '*' untuk pekerjaan sistem (login, pekerjaan latar).
-- Tanpa setelan, tidak ada baris yang terlihat.

DO $$
BEGIN
    -- Peran berlaku untuk seluruh server, jadi mungkin sudah dibuat basis data lain.
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'agora_app') THEN
        CREATE ROLE agora_app NOLOGIN NOSUPERUSER NOBYPASSRLS;
        EXECUTE format('GRANT agora_app TO %I', current_user);
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END $$;

DO $$
DECLARE
    s text;
    r record;
    reach constant text := '(SELECT current_setting(''agora.org'', true))';
    condition text;
BEGIN
    FOREACH s IN ARRAY ARRAY['iam', 'questionnaire', 'region', 'campaign', 'listing', 'response',
        'notify', 'workforce', 'assignment', 'sample', 'quality', 'monitor', 'export']
    LOOP
        EXECUTE format('GRANT USAGE ON SCHEMA %I TO agora_app', s);
        EXECUTE format('GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA %I TO agora_app', s);
        EXECUTE format('GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA %I TO agora_app', s);
    END LOOP;

    REVOKE UPDATE, DELETE ON notify.audit_log FROM agora_app;

    -- Tabel yang menyimpan org_id sendiri.
    FOR r IN
        SELECT c.oid::regclass AS tbl FROM pg_class c
        JOIN pg_namespace n ON n.oid = c.relnamespace
        JOIN pg_attribute a ON a.attrelid = c.oid AND a.attname = 'org_id' AND NOT a.attisdropped
        WHERE c.relkind = 'r' AND n.nspname IN ('iam', 'questionnaire', 'region', 'campaign',
            'listing', 'response', 'notify', 'workforce', 'export')
    LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', r.tbl);
        EXECUTE format('CREATE POLICY organisasi ON %s TO agora_app USING (%s IN (''*'', org_id::text))',
            r.tbl, reach);
    END LOOP;
    ALTER TABLE iam.org ENABLE ROW LEVEL SECURITY;
    EXECUTE format('CREATE POLICY organisasi ON iam.org TO agora_app USING (%s IN (''*'', id::text))', reach);

    -- Tabel lain mengikuti induknya, yang juga disaring.
    FOR r IN SELECT * FROM (VALUES
        ('iam.role_grant', 'user_id', 'iam.user_account'),
        ('iam.scope', 'user_id', 'iam.user_account'),
        ('iam.session', 'user_id', 'iam.user_account'),
        ('iam.recovery_code', 'user_id', 'iam.user_account'),
        ('questionnaire.form_version', 'form_id', 'questionnaire.form'),
        ('region.reference_item', 'list_id', 'region.reference_list'),
        ('campaign.stage', 'campaign_id', 'campaign.campaign'),
        ('campaign.stage_target', 'stage_id', 'campaign.stage'),
        ('listing.unit_version', 'unit_id', 'listing.unit'),
        ('listing.block', 'campaign_id', 'campaign.campaign'),
        ('listing.distinct_pair', 'unit_a', 'listing.unit'),
        ('listing.frame', 'campaign_id', 'campaign.campaign'),
        ('listing.frame_unit', 'frame_id', 'listing.frame'),
        ('response.response_event', 'response_id', 'response.response'),
        ('response.response_snapshot', 'response_id', 'response.response'),
        ('response.status_change', 'response_id', 'response.response'),
        ('response.visit', 'response_id', 'response.response'),
        ('response.blind_index', 'response_id', 'response.response'),
        ('response.media', 'response_id', 'response.response'),
        ('response.respondent_session', 'response_id', 'response.response'),
        ('response.match_candidate', 'response_id', 'response.response'),
        ('response.email_check', 'link_id', 'response.access_link'),
        ('workforce.engagement', 'campaign_id', 'campaign.campaign'),
        ('workforce.training_result', 'campaign_id', 'campaign.campaign'),
        ('workforce.team', 'campaign_id', 'campaign.campaign'),
        ('workforce.team_member', 'campaign_id', 'campaign.campaign'),
        ('assignment.assignment', 'campaign_id', 'campaign.campaign'),
        ('assignment.assignment_history', 'assignment_id', 'assignment.assignment'),
        ('sample.sample_draw', 'campaign_id', 'campaign.campaign'),
        ('sample.sample_unit', 'draw_id', 'sample.sample_draw'),
        ('sample.replacement', 'draw_id', 'sample.sample_draw'),
        ('sample.stage_draw', 'draw_id', 'sample.sample_draw'),
        ('quality.review', 'response_id', 'response.response'),
        ('quality.review_note', 'response_id', 'response.response'),
        ('quality.quality_flag', 'response_id', 'response.response'),
        ('quality.reinterview', 'origin_id', 'response.response'),
        ('quality.pattern', 'stage_id', 'campaign.stage'),
        ('monitor.stage_summary', 'stage_id', 'campaign.stage')
    ) AS t (child, fk, parent)
    LOOP
        condition := format('%s = ''*'' OR EXISTS (SELECT 1 FROM %s induk WHERE induk.id = %s.%I)',
            reach, r.parent, split_part(r.child, '.', 2), r.fk);
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', r.child);
        EXECUTE format('CREATE POLICY organisasi ON %s TO agora_app USING (%s)', r.child, condition);
    END LOOP;

    -- Partisi hanya boleh dibuka lewat tabel induknya, supaya kebijakannya tidak terlewati.
    FOR r IN SELECT inhrelid::regclass AS tbl FROM pg_inherits
             WHERE inhparent = 'response.response_event'::regclass
    LOOP
        EXECUTE format('REVOKE ALL ON %s FROM agora_app', r.tbl);
    END LOOP;
END $$;

-- agora_app tidak boleh membuat tabel, jadi partisi kegiatan dibuat lewat fungsi ini.
CREATE FUNCTION response.ensure_partition(campaign uuid) RETURNS void
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    EXECUTE format(
        'CREATE TABLE IF NOT EXISTS response.%I PARTITION OF response.response_event FOR VALUES IN (%L)',
        'response_event_' || replace(campaign::text, '-', ''), campaign);
END $$;
REVOKE ALL ON FUNCTION response.ensure_partition(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION response.ensure_partition(uuid) TO agora_app;
