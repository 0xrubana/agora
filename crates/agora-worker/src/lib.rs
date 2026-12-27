//! Pekerjaan latar: surel, ekspor, rekap dasbor, dan pola isian.
//!
//! Beberapa salinan boleh berjalan bersamaan; antreannya dikunci di PostgreSQL.

use std::future::Future;
use std::time::Duration;

use agora_iam::{Cx, Error, tenant};
use agora_notify::Mailer;

/// Mengulang `job` selamanya. Galat dicatat, lalu dicoba lagi pada giliran berikutnya.
async fn every<F: Future<Output = Result<bool, Error>>>(
    name: &str,
    pause: Duration,
    mut job: impl FnMut() -> F,
) {
    loop {
        match job().await {
            Ok(true) => continue, // masih ada antrean
            Ok(false) => {}
            Err(e) => eprintln!("agora-worker: {name}: {e}"),
        }
        tokio::time::sleep(pause).await;
    }
}

pub async fn run(cx: Cx, mailer: Option<Mailer>) {
    let mail = every("surel", Duration::from_secs(5), async || match &mailer {
        Some(mailer) => Ok(agora_notify::deliver(&cx, mailer).await? > 0),
        None => Ok(false),
    });
    let export = every("ekspor", Duration::from_secs(2), async || {
        agora_export::work(&cx).await
    });
    let summary = every("rekap", Duration::from_secs(60), async || {
        for stage in agora_campaign::running_stages(&cx).await? {
            agora_monitor::refresh(&cx, stage.id).await?;
        }
        Ok(false)
    });
    let pattern = every("pola isian", Duration::from_secs(1800), async || {
        for stage in agora_campaign::running_stages(&cx).await? {
            agora_quality::update_patterns(&cx, stage.id).await?;
        }
        Ok(false)
    });
    tenant::system(async { tokio::join!(mail, export, summary, pattern) }).await;
}

/// Apakah pengiriman surel sudah disiapkan di server ini.
pub fn mail_configured() -> bool {
    std::env::var_os("AGORA_SMTP_URL").is_some()
}

/// Pengirim surel dari `AGORA_SMTP_URL` dan `AGORA_EMAIL_FROM`; `None` bila belum diatur.
pub fn mailer_from_env() -> Result<Option<Mailer>, Error> {
    let Ok(url) = std::env::var("AGORA_SMTP_URL") else {
        return Ok(None);
    };
    let from = std::env::var("AGORA_EMAIL_FROM")
        .map_err(|_| Error::Internal("AGORA_EMAIL_FROM belum diatur".into()))?;
    Mailer::new(&url, &from).map(Some)
}
