//! Role scopes: which campaigns and regions someone may view.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    Role, User,
    common::{Cx, Error, Result, invalid},
};

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Scope {
    pub role: Role,
    /// Empty means every campaign.
    pub campaign_id: Option<Uuid>,
    /// Region code prefix; empty means every region.
    #[serde(default)]
    pub region_code: String,
}

pub async fn list_scopes(cx: &Cx, org_id: Uuid, user_id: Uuid) -> Result<Vec<Scope>> {
    let rows = sqlx::query!(
        "SELECT s.role, s.campaign_id, s.region_code
         FROM iam.scope s JOIN iam.user_account u ON u.id = s.user_id
         WHERE s.user_id = $1 AND u.org_id = $2 ORDER BY s.role, s.campaign_id, s.region_code",
        user_id,
        org_id
    )
    .fetch_all(&cx.db)
    .await?;
    let scopes = rows.into_iter().filter_map(|row| {
        Some(Scope {
            role: Role::parse(&row.role)?,
            campaign_id: row.campaign_id,
            region_code: row.region_code,
        })
    });
    Ok(scopes.collect())
}

pub async fn set_scopes(cx: &Cx, org_id: Uuid, user_id: Uuid, scopes: Vec<Scope>) -> Result<()> {
    if scopes.len() > 500 {
        return invalid("Maksimal 500 cakupan per pengguna.");
    }
    let mut tx = cx.db.begin().await?;
    sqlx::query_scalar!(
        "SELECT id FROM iam.user_account WHERE id = $1 AND org_id = $2 FOR UPDATE",
        user_id,
        org_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound("Pengguna"))?;
    sqlx::query!("DELETE FROM iam.scope WHERE user_id = $1", user_id)
        .execute(&mut *tx)
        .await?;
    for scope in scopes {
        sqlx::query!(
            "INSERT INTO iam.scope (user_id, role, campaign_id, region_code)
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
            user_id,
            scope.role.as_str(),
            scope.campaign_id,
            scope.region_code.trim()
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(tx.commit().await?)
}

/// Region code prefixes that may be viewed in one campaign, combined over the user's `roles`. An
/// empty prefix means every region. Fails when there are none at all.
pub async fn reach(cx: &Cx, user: &User, roles: &[Role], campaign: Uuid) -> Result<Vec<String>> {
    if user.is_superadmin() {
        return Ok(vec![String::new()]);
    }
    let scopes = list_scopes(cx, user.org_id, user.id).await?;
    let mut prefixes = vec![];
    for role in roles.iter().filter(|r| user.has_role(**r)) {
        let mut own = scopes.iter().filter(|s| s.role == *role).peekable();
        if own.peek().is_none() {
            return Ok(vec![String::new()]);
        }
        prefixes.extend(
            own.filter(|s| s.campaign_id.is_none_or(|c| c == campaign))
                .map(|s| s.region_code.clone()),
        );
    }
    if prefixes.is_empty() {
        return Err(Error::Forbidden);
    }
    Ok(prefixes)
}

/// Campaigns that may be viewed; `None` means all.
pub async fn visible_campaigns(cx: &Cx, user: &User, roles: &[Role]) -> Result<Option<Vec<Uuid>>> {
    if user.is_superadmin() {
        return Ok(None);
    }
    let scopes = list_scopes(cx, user.org_id, user.id).await?;
    let mut ids = vec![];
    for role in roles.iter().filter(|r| user.has_role(**r)) {
        let own: Vec<_> = scopes.iter().filter(|s| s.role == *role).collect();
        if own.is_empty() || own.iter().any(|s| s.campaign_id.is_none()) {
            return Ok(None);
        }
        ids.extend(own.iter().filter_map(|s| s.campaign_id));
    }
    Ok(Some(ids))
}

/// Whether a region code falls under one of the prefixes.
pub fn covers(prefixes: &[String], region: &str) -> bool {
    prefixes.iter().any(|p| region.starts_with(p.as_str()))
}
