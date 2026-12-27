use agora_iam::{Cx, Vault, tenant};

/// For deployments that separate the worker from the API. Migrations are run by agora-api.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let var = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
    let cx = Cx {
        db: tenant::pool(10, var("DATABASE_URL")?.parse()?),
        vault: Vault::new(&var("AGORA_KEY")?)?,
    };
    println!("agora-worker: running");
    tokio::select! {
        () = agora_worker::run(cx, agora_worker::mailer_from_env()?) => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}
