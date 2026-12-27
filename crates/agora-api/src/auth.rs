//! `/v1/auth`: sign in, sign out, own account. Also the session check for other routes.

use std::sync::{Arc, OnceLock};

use agora_campaign::StageInfo;
use agora_iam::{Actor, Identified, OrgSettings, Role, Session, User, tenant};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, ErrorBody},
};

/// A valid session, including one that still uses a temporary password or has not entered its
/// two-factor code. Only for `/v1/auth`.
pub struct AnySession {
    pub user: User,
    pub token: String,
    two_factor: bool,
    needs: Option<Needs>,
}

/// The one thing that must be completed before the account can be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Needs {
    #[serde(rename = "kode")]
    Code,
    #[serde(rename = "ganti_sandi")]
    ChangePassword,
    #[serde(rename = "aktifkan_dua_faktor")]
    EnableTwoFactor,
}

impl AnySession {
    /// Rejects sessions whose code has not been checked yet.
    fn verified(self) -> Result<Self, ApiError> {
        match self.needs {
            Some(Needs::Code) => Err(ApiError::NeedsCode),
            _ => Ok(self),
        }
    }
}

impl FromRequestParts<AppState> for AnySession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthenticated)?
            .to_owned();
        let Identified {
            user,
            two_factor,
            verified,
            must_enroll,
        } = agora_iam::authenticate(&state.cx.db, &token)
            .await?
            .ok_or(ApiError::Unauthenticated)?;
        tenant::enter(user.org_id);
        let needs = if !verified {
            Some(Needs::Code)
        } else if user.must_change_password {
            Some(Needs::ChangePassword)
        } else if must_enroll {
            Some(Needs::EnableTwoFactor)
        } else {
            None
        };
        if let Some(who) = parts.extensions.get::<Who>() {
            let _ = who.0.set(Actor::from(&user));
        }
        Ok(AnySession {
            user,
            token,
            two_factor,
            needs,
        })
    }
}

/// A user who has set their own password and has the system admin role.
pub struct Admin(pub User);

impl FromRequestParts<AppState> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        with_role(parts, state, Role::SystemAdmin).await.map(Admin)
    }
}

/// A user who may design questionnaires.
pub struct Designer(pub User);

impl FromRequestParts<AppState> for Designer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        with_role(parts, state, Role::QuestionnaireDesigner)
            .await
            .map(Designer)
    }
}

/// A user who has set their own password, whatever their role.
pub struct Member(pub User);

impl FromRequestParts<AppState> for Member {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let AnySession { user, needs, .. } = AnySession::from_request_parts(parts, state).await?;
        match needs {
            Some(Needs::Code) => Err(ApiError::NeedsCode),
            Some(Needs::ChangePassword) => Err(ApiError::MustChangePassword),
            Some(Needs::EnableTwoFactor) => Err(ApiError::MustEnroll),
            None => Ok(Member(user)),
        }
    }
}

impl Member {
    /// At least one of these roles.
    pub fn need(&self, roles: &[Role]) -> Result<Actor, ApiError> {
        if roles.iter().any(|r| self.0.has_role(*r)) {
            Ok(Actor::from(&self.0))
        } else {
            Err(ApiError::Forbidden)
        }
    }

    /// Regions that may be viewed in one campaign.
    pub async fn reach(
        &self,
        state: &AppState,
        campaign: Uuid,
        roles: &[Role],
    ) -> Result<Vec<String>, ApiError> {
        self.need(roles)?;
        agora_campaign::get(&state.cx, self.0.org_id, campaign).await?;
        Ok(agora_iam::reach(&state.cx, &self.0, roles, campaign).await?)
    }

    /// Same, for one stage.
    pub async fn stage(
        &self,
        state: &AppState,
        stage: Uuid,
        roles: &[Role],
    ) -> Result<(StageInfo, Vec<String>), ApiError> {
        self.need(roles)?;
        let info = agora_campaign::stage_info(&state.cx, self.0.org_id, stage).await?;
        let reach = agora_iam::reach(&state.cx, &self.0, roles, info.campaign_id).await?;
        Ok((info, reach))
    }
}

/// Set when the session is recognised, then read by the audit logger.
#[derive(Clone, Default)]
pub struct Who(pub Arc<OnceLock<Actor>>);

async fn with_role(parts: &mut Parts, state: &AppState, role: Role) -> Result<User, ApiError> {
    let Member(user) = Member::from_request_parts(parts, state).await?;
    if !user.has_role(role) {
        return Err(ApiError::Forbidden);
    }
    Ok(user)
}

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(login))
        .routes(routes!(logout))
        .routes(routes!(me))
        .routes(routes!(change_password))
        .routes(routes!(begin_two_factor))
        .routes(routes!(enable_two_factor))
        .routes(routes!(verify_two_factor))
        .routes(routes!(disable_two_factor))
        .routes(routes!(organization, set_organization))
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    current: String,
    new: String,
}

#[utoipa::path(post, path = "/v1/auth/login", request_body = LoginRequest, responses(
    (status = 200, body = Session),
    (status = 401, body = ErrorBody),
    (status = 429, body = ErrorBody),
))]
pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<Session>, ApiError> {
    Ok(Json(
        agora_iam::login(&state.cx.db, &body.email, body.password).await?,
    ))
}

#[utoipa::path(post, path = "/v1/auth/logout", security(("sesi" = [])), responses(
    (status = 204), (status = 401, body = ErrorBody),
))]
pub async fn logout(
    State(state): State<AppState>,
    session: AnySession,
) -> Result<StatusCode, ApiError> {
    agora_iam::logout(&state.cx.db, &session.token).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/auth/me", security(("sesi" = [])), responses(
    (status = 200, body = Me), (status = 401, body = ErrorBody),
))]
pub async fn me(session: AnySession) -> Json<Me> {
    Json(Me {
        user: session.user,
        two_factor: session.two_factor,
        needs: session.needs,
    })
}

#[derive(Serialize, ToSchema)]
pub struct Me {
    #[serde(flatten)]
    user: User,
    /// Two-factor authentication is active.
    two_factor: bool,
    needs: Option<Needs>,
}

#[derive(Deserialize, ToSchema)]
pub struct Code {
    code: String,
}

#[derive(Serialize, ToSchema)]
pub struct TwoFactorSetup {
    secret: String,
    qr_svg: String,
}

#[derive(Serialize, ToSchema)]
pub struct RecoveryCodes {
    /// Shown only once.
    codes: Vec<String>,
}

#[utoipa::path(post, path = "/v1/auth/two-factor/setup", responses((status = 200, body = TwoFactorSetup)))]
pub async fn begin_two_factor(
    State(state): State<AppState>,
    session: AnySession,
) -> Result<Json<TwoFactorSetup>, ApiError> {
    let session = session.verified()?;
    let made = agora_iam::begin_two_factor(&state.cx, &session.user).await?;
    Ok(Json(TwoFactorSetup {
        qr_svg: agora_workforce::qr_svg(&made.uri)?,
        secret: made.secret,
    }))
}

#[utoipa::path(post, path = "/v1/auth/two-factor/enable", request_body = Code,
    responses((status = 200, body = RecoveryCodes)))]
pub async fn enable_two_factor(
    State(state): State<AppState>,
    session: AnySession,
    Json(body): Json<Code>,
) -> Result<Json<RecoveryCodes>, ApiError> {
    let session = session.verified()?;
    let codes =
        agora_iam::enable_two_factor(&state.cx, &session.user, &session.token, &body.code).await?;
    Ok(Json(RecoveryCodes { codes }))
}

#[utoipa::path(post, path = "/v1/auth/two-factor/verify", request_body = Code, responses((status = 204)))]
pub async fn verify_two_factor(
    State(state): State<AppState>,
    session: AnySession,
    Json(body): Json<Code>,
) -> Result<StatusCode, ApiError> {
    agora_iam::verify_two_factor(&state.cx, &session.user, &session.token, &body.code).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/auth/two-factor/disable", request_body = Code, responses((status = 204)))]
pub async fn disable_two_factor(
    State(state): State<AppState>,
    Member(user): Member,
    Json(body): Json<Code>,
) -> Result<StatusCode, ApiError> {
    agora_iam::disable_two_factor(&state.cx, &user, &body.code).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/organization", responses((status = 200, body = OrgSettings)))]
pub async fn organization(
    State(state): State<AppState>,
    Admin(admin): Admin,
) -> Result<Json<OrgSettings>, ApiError> {
    Ok(Json(
        agora_iam::org_settings(&state.cx, admin.org_id).await?,
    ))
}

#[utoipa::path(put, path = "/v1/organization", request_body = OrgSettings, responses((status = 204)))]
pub async fn set_organization(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Json(body): Json<OrgSettings>,
) -> Result<StatusCode, ApiError> {
    agora_iam::set_org_settings(&state.cx, admin.org_id, &body).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/auth/password", security(("sesi" = [])),
    request_body = ChangePasswordRequest, responses(
    (status = 204),
    (status = 401, body = ErrorBody),
    (status = 422, body = ErrorBody),
    (status = 429, body = ErrorBody),
))]
pub async fn change_password(
    State(state): State<AppState>,
    session: AnySession,
    Json(body): Json<ChangePasswordRequest>,
) -> Result<StatusCode, ApiError> {
    let session = session.verified()?;
    agora_iam::change_password(
        &state.cx.db,
        &session.user,
        &session.token,
        body.current,
        body.new,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
