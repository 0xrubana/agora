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
    /// Tetap antarversi, untuk dibaca program.
    code: &'static str,
    /// Untuk ditampilkan ke pengguna.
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

/// Rinciannya hanya untuk log.
fn internal(error: &dyn std::fmt::Display) -> Response {
    eprintln!("agora-api: {error}");
    let body = ErrorBody {
        code: "kesalahan_server",
        message: "Terjadi kesalahan di server.".to_owned(),
    };
    (StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response()
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            ApiError::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                "belum_masuk",
                "Sesi tidak berlaku. Masuk kembali.".to_owned(),
            ),
            ApiError::MustChangePassword => (
                StatusCode::FORBIDDEN,
                "wajib_ganti_sandi",
                "Ganti kata sandi sementara terlebih dahulu.".to_owned(),
            ),
            ApiError::NeedsCode => (
                StatusCode::FORBIDDEN,
                "perlu_kode",
                "Masukkan kode autentikasi dua faktor terlebih dahulu.".to_owned(),
            ),
            ApiError::MustEnroll => (
                StatusCode::FORBIDDEN,
                "wajib_dua_faktor",
                "Aktifkan autentikasi dua faktor terlebih dahulu.".to_owned(),
            ),
            ApiError::Forbidden => (
                StatusCode::FORBIDDEN,
                "tidak_berhak",
                "Peran Anda tidak memiliki akses ke bagian ini.".to_owned(),
            ),
            ApiError::Iam(error) => {
                let (status, code) = match &error {
                    IamError::InvalidCredentials => (StatusCode::UNAUTHORIZED, "kredensial_salah"),
                    IamError::TooManyAttempts => {
                        (StatusCode::TOO_MANY_REQUESTS, "terlalu_banyak_percobaan")
                    }
                    IamError::WrongPassword => (StatusCode::UNPROCESSABLE_ENTITY, "sandi_salah"),
                    IamError::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "tidak_valid"),
                    IamError::EmailTaken => (StatusCode::CONFLICT, "email_dipakai"),
                    IamError::LastAdmin => (StatusCode::CONFLICT, "admin_terakhir"),
                    IamError::OwnPassword => (StatusCode::CONFLICT, "akun_sendiri"),
                    IamError::NotFound => (StatusCode::NOT_FOUND, "tidak_ditemukan"),
                    IamError::Database(_) | IamError::Internal(_) => {
                        return internal(&error);
                    }
                };
                (status, code, error.to_string())
            }
            ApiError::Module(error) => {
                use agora_iam::Error;
                let (status, code) = match &error {
                    Error::NotFound(_) => (StatusCode::NOT_FOUND, "tidak_ditemukan"),
                    Error::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "tidak_valid"),
                    Error::Conflict(_) => (StatusCode::CONFLICT, "bentrok"),
                    Error::Forbidden => (StatusCode::FORBIDDEN, "tidak_berhak"),
                    Error::TooMany => (StatusCode::TOO_MANY_REQUESTS, "terlalu_banyak_percobaan"),
                    Error::Database(_) | Error::Internal(_) => return internal(&error),
                };
                (status, code, error.to_string())
            }
            ApiError::Form(error) => {
                let (status, code) = match &error {
                    FormError::NotFound => (StatusCode::NOT_FOUND, "tidak_ditemukan"),
                    FormError::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "tidak_valid"),
                    FormError::CodeTaken => (StatusCode::CONFLICT, "kode_dipakai"),
                    FormError::Stale => (StatusCode::CONFLICT, "revisi_lama"),
                    FormError::Published => (StatusCode::CONFLICT, "sudah_terbit"),
                    FormError::DraftExists => (StatusCode::CONFLICT, "draf_sudah_ada"),
                    FormError::Database(_) | FormError::Internal(_) => return internal(&error),
                };
                (status, code, error.to_string())
            }
        };
        (status, Json(ErrorBody { code, message })).into_response()
    }
}
