# Migrations

SQLx migrations for PostgreSQL and PostGIS. Each module has its own database schema. `agora-api` runs pending migrations on startup. An applied migration must never be edited, not even its comments, because SQLx compares checksums; add a new file instead.

New tables need grants and a Row-Level Security policy for the `agora_app` role, as in migration 0010. The test `every_table_has_a_policy` fails when they are missing.
