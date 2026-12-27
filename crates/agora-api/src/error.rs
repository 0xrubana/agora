use agora_iam::IamError;
use agora_questionnaire::FormError;
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    /// Stable across versions, meant for programs.
    code: &'static str,
    /// Meant to be shown to users.
    message: String,
}

pub enum ApiError {
    Unauthenticated,
    MustChangePassword,
    NeedsCode,
    MustEnroll,
    Forbidden,
    Iam(IamError),
    Form(FormError),
    Module(agora_iam::Error),
}

impl From<agora_iam::Error> for ApiError {
    fn from(error: agora_iam::Error) -> Self {
        ApiError::Module(error)
    }
}

impl From<IamError> for ApiError {
    fn from(error: IamError) -> Self {
        ApiError::Iam(error)
    }
}

impl From<FormError> for ApiError {
    fn from(error: FormError) -> Self {
        ApiError::Form(error)
    }
}

/// Details are for the log only.
fn internal(error: &dyn std::fmt::Display) -> Response {
    eprintln!("agora-api: {error}");
    let body = ErrorBody {
        code: "server_error",
        message: "Terjadi kesalahan di server.".to_owned(),
    };
    (StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response()
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            ApiError::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Sesi tidak berlaku. Masuk kembali.".to_owned(),
            ),
            ApiError::MustChangePassword => (
                StatusCode::FORBIDDEN,
                "must_change_password",
                "Ganti kata sandi sementara terlebih dahulu.".to_owned(),
            ),
            ApiError::NeedsCode => (
                StatusCode::FORBIDDEN,
                "code_required",
                "Masukkan kode autentikasi dua faktor terlebih dahulu.".to_owned(),
            ),
            ApiError::MustEnroll => (
                StatusCode::FORBIDDEN,
                "must_enroll",
                "Aktifkan autentikasi dua faktor terlebih dahulu.".to_owned(),
            ),
            ApiError::Forbidden => (
                StatusCode::FORBIDDEN,
                "forbidden",
                "Peran Anda tidak memiliki akses ke bagian ini.".to_owned(),
            ),
            ApiError::Iam(error) => {
                let (status, code) = match &error {
                    IamError::InvalidCredentials => {
                        (StatusCode::UNAUTHORIZED, "invalid_credentials")
                    }
                    IamError::TooManyAttempts => {
                        (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts")
                    }
                    IamError::WrongPassword => (StatusCode::UNPROCESSABLE_ENTITY, "wrong_password"),
                    IamError::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
                    IamError::EmailTaken => (StatusCode::CONFLICT, "email_taken"),
                    IamError::LastAdmin => (StatusCode::CONFLICT, "last_admin"),
                    IamError::OwnPassword => (StatusCode::CONFLICT, "own_account"),
                    IamError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
                    IamError::Database(_) | IamError::Internal(_) => {
                        return internal(&error);
                    }
                };
                (status, code, error.to_string())
            }
            ApiError::Module(error) => {
                use agora_iam::Error;
                let (status, code) = match &error {
                    Error::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
                    Error::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
                    Error::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
                    Error::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
                    Error::TooMany => (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts"),
                    Error::Database(_) | Error::Internal(_) => return internal(&error),
                };
                (status, code, error.to_string())
            }
            ApiError::Form(error) => {
                let (status, code) = match &error {
                    FormError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
                    FormError::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
                    FormError::CodeTaken => (StatusCode::CONFLICT, "code_taken"),
                    FormError::Stale => (StatusCode::CONFLICT, "stale_revision"),
                    FormError::Published => (StatusCode::CONFLICT, "published"),
                    FormError::DraftExists => (StatusCode::CONFLICT, "draft_exists"),
                    FormError::Database(_) | FormError::Internal(_) => return internal(&error),
                };
                (status, code, error.to_string())
            }
        };
        (status, Json(ErrorBody { code, message })).into_response()
    }
}
