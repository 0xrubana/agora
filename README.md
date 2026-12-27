# AGORA

A survey and census data platform: Rust backend (Axum), Svelte web apps with Tailwind CSS, and PostgreSQL with PostGIS. Every module is in place except the Android app (`apps/capi`, `crates/agora-device`).

## Layout

| Folder | Contents |
|---|---|
| `crates/agora-form` | Questionnaire engine without I/O (native and WASM) |
| `crates/agora-sampling` | Sampling algorithms without I/O |
| `crates/agora-sync-proto` | Message types shared by the server and devices |
| `crates/modules/*` | Backend modules, one crate each |
| `crates/agora-api` | Axum routes and module assembly |
| `crates/agora-worker` | Background jobs |
| `crates/agora-device` | Storage and synchronisation on Android (phase 3) |
| `apps/web` | Management, questionnaire designer, interviews |
| `apps/cawi` | Self-completion by respondents |
| `apps/capi` | Tauri 2 Android (phase 3) |
| `packages/form-ui` | Svelte questionnaire components |
| `packages/ui` | Design system |
| `packages/api-client` | TypeScript client generated from OpenAPI |
| `migrations` | Database migrations |
| `deploy` | Deployment files |

## Module rules

A module only calls the public interface of other modules, never their tables. Dependencies between modules are listed in each `Cargo.toml`; Cargo rejects circular ones.

## Language

Code, documentation, logs, and command-line messages are in English. Everything shown on screen is in Indonesian, including the error messages the API and the questionnaire engine return. The questionnaire language keeps its Indonesian keywords (`kuesioner`, `variabel`, `blok`, `rule`), and so do CSV column names and stored values such as `petugas` and `terkirim`, because they are part of the data format.

## Running

Requires Rust 1.101 or later with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli`, npm, and Docker. A suitable Node is installed locally through the npm package `node`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked   # must match the wasm-bindgen version in Cargo.lock
npm install
cp .env.example .env                      # then set AGORA_KEY
docker compose -f deploy/compose.yaml up -d
```

Then run these in three terminals:

```sh
cargo run -p agora-api      # http://127.0.0.1:8080
npm run dev:web             # http://localhost:5190, for staff
npm run dev:cawi            # http://localhost:5191, for respondents
```

### Default accounts

While the database is empty, `agora-api` creates one account per role:

| Email | Role |
|---|---|
| `superadmin@agora.local` | Every role, in all campaigns and regions |
| `admin@agora.local` | System admin |
| `manajer@agora.local` | Campaign manager |
| `perancang@agora.local` | Questionnaire designer |
| `metodolog@agora.local` | Methodologist |
| `pengawas@agora.local` | Supervisor |
| `petugas@agora.local` | Field worker |
| `analis@agora.local` | Analyst |

They all use the password in `AGORA_INITIAL_PASSWORD`, at least 10 characters. When it is empty, the password is random, printed once in the terminal, and must be changed at first sign-in. For real use, leave it empty, then change the email addresses or deactivate unused accounts.

Superadmins are still bound by the separation of duties: they cannot review documents they filled in or decide on their own requests. If no administrator can sign in, create a new superadmin:

```sh
cargo run -p agora-api -- create-admin name@example.org "Full Name"
```

On startup, `agora-api` reads `.env`, runs the migrations, and starts the background jobs (email, export, answer patterns).

## How a survey runs

1. An admin creates accounts, uploads regions, and requires two-factor authentication if needed.
2. A designer builds the questionnaire block by block or as text, tests it, then publishes it.
3. A manager creates the campaign and its stages, uploads the unit list or assigns blocks for listing, then starts the campaign.
4. A methodologist freezes the frame and draws the sample, if the survey uses one.
5. The manager assigns tasks to field workers, or sends self-completion invitations.
6. Supervisors review submissions; progress and quality are shown on the dashboard.
7. Documents are made final, then an analyst exports the data.

## Deployment

| Variable | Used by | Purpose |
|---|---|---|
| `AGORA_KEY` | API, worker | Identity encryption key, 64 hexadecimal digits |
| `AGORA_INITIAL_PASSWORD` | API | Password of the default accounts, for trials only |
| `AGORA_SMTP_URL`, `AGORA_EMAIL_FROM` | API, worker | Email delivery |
| `DATABASE_URL` | API, worker | The database owner. Used for migrations; every connection then switches to the `agora_app` role, which is restricted per organisation |
| `AGORA_WORKER=off` | API | When `agora-worker` runs as its own process |
| `AGORA_API_URL` | web, cawi | API address as seen by the SvelteKit server |
| `AGORA_CAWI_URL` | web | Public address of the respondent app, printed on invitations and assignment letters |
| `ORIGIN` | web, cawi | Public address of the app itself, with HTTPS |
| `BODY_SIZE_LIMIT` | web, cawi | Set to `40M`, so that photo and large CSV uploads are not rejected |
| `ADDRESS_HEADER` | cawi | Header with the visitor's address when behind a proxy, for example `X-Forwarded-For` |

The API must not be exposed to the internet; only web and cawi call it. Keep `AGORA_KEY` separate from the database backups.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace      # needs a running database
npm run check
npm run build
```

The load test uses its own empty database, never one that is in use. See the top of `scripts/load_test.mjs`.

After changing API routes, run `npm run gen:api`. SQL queries are checked at compile time against `DATABASE_URL`, or against the `.sqlx` folder when that variable is missing. After changing queries, run `cargo sqlx prepare --workspace` (install it with `cargo install sqlx-cli --no-default-features --features postgres`) and commit `.sqlx`.
