use agora_api::{AppState, MIGRATOR, app, openapi, seed};
use agora_iam::{Role, Vault, tenant};
use sqlx::{
    Connection,
    postgres::{PgConnectOptions, PgConnection},
};

const USAGE: &str = r#"Usage:
  agora-api                                    runs the server
  agora-api create-admin <email> "<name>" [organisation]
  agora-api openapi                            prints the OpenAPI schema"#;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    match args[..] {
        [] => serve().await,
        ["openapi"] => {
            println!("{}", serde_json::to_string_pretty(&openapi())?);
            Ok(())
        }
        ["create-admin", email, name] => create_admin(email, name, "Organisasi utama").await,
        ["create-admin", email, name, org] => create_admin(email, name, org).await,
        ["create-admin", ..] => {
            usage_error("create-admin needs an email and a name; put the name in quotes.")
        }
        _ => usage_error("Unknown command."),
    }
}

fn usage_error(message: &str) -> ! {
    eprintln!("{message}\n\n{USAGE}");
    std::process::exit(2);
}

/// Key for encrypting identities. Without the same key, existing data can no longer be opened.
fn vault() -> Result<Vault, Box<dyn std::error::Error>> {
    let key = std::env::var("AGORA_KEY").map_err(|_| {
        "AGORA_KEY is not set. Create one with `openssl rand -hex 32`, store it in .env, and \
                 back it up somewhere safe."
    })?;
    Ok(Vault::new(&key)?)
}

async fn connect() -> Result<AppState, Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set")?;
    let options: PgConnectOptions = url.parse()?;
    // Migrations run as the database owner; everything else uses the agora_app role.
    let mut owner = PgConnection::connect_with(&options).await?;
    MIGRATOR.run(&mut owner).await?;
    owner.close().await?;
    Ok(AppState::new(tenant::pool(20, options), vault()?))
}

async fn create_admin(
    email: &str,
    name: &str,
    org: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let state = connect().await?;
    let created = tenant::system(agora_iam::create_admin(
        &state.cx.db,
        org,
        email,
        name,
        Role::Superadmin,
    ))
    .await?;
    println!("Superadmin created: {}", created.user.email);
    println!("Temporary password: {}", created.temporary_password);
    Ok(())
}

async fn default_accounts(state: &AppState) -> Result<(), Box<dyn std::error::Error>> {
    let chosen = std::env::var("AGORA_INITIAL_PASSWORD")
        .ok()
        .filter(|p| !p.is_empty());
    let made = tenant::system(seed::default_accounts(&state.cx, chosen.as_deref())).await?;
    let Some(password) = made else { return Ok(()) };
    println!("The database is empty, so the default accounts were created:");
    for (email, name, _) in seed::ACCOUNTS {
        println!("  {email:<24} {name}");
    }
    match chosen {
        Some(_) => {
            println!("Their password is AGORA_INITIAL_PASSWORD. Change it before real use.")
        }
        None => println!("Temporary password for all of them: {password}"),
    }
    Ok(())
}

async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let state = connect().await?;
    default_accounts(&state).await?;
    let addr = std::env::var("AGORA_API_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("agora-api: http://{}", listener.local_addr()?);
    // `AGORA_WORKER=off` when agora-worker runs separately.
    if std::env::var("AGORA_WORKER").as_deref() != Ok("off") {
        let mailer = agora_worker::mailer_from_env()?;
        if mailer.is_none() {
            println!("agora-api: AGORA_SMTP_URL is not set; emails wait in the queue");
        }
        tokio::spawn(agora_worker::run(state.cx.clone(), mailer));
    }
    axum::serve(listener, app(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
