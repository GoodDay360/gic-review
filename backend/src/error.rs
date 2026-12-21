//! Application error type. Every error is returned as
//! `{ "error": { "code": "...", "message": "..." } }` with no internal details.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Validation(String),
    #[error("authentication required")]
    Unauthorized,
    #[error("invalid email or password")]
    InvalidCredentials,
    #[error("you do not have permission to do this")]
    Forbidden,
    #[error("API keys cannot be used for this endpoint; log in to the dashboard instead")]
    ApiKeyNotAllowed,
    #[error("this API key is missing the required scope: {0}")]
    MissingScope(String),
    #[error("{0}")]
    NotYourCategory(String),
    #[error("only the owner can {0}")]
    OwnerOnly(String),
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    PayloadTooLarge(String),
    #[error("{0}")]
    UnsupportedMediaType(String),
    /// A feature that needs server configuration that is missing.
    #[error("{0}")]
    ServiceUnavailable(String),
    /// An outside service (YouTube) failed or refused the request.
    #[error("{0}")]
    Upstream(String),
    #[error("too many attempts, please wait a minute and try again")]
    TooManyRequests,
    #[error("internal server error")]
    Internal(#[from] anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "validation_error"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::OwnerOnly(_) => (StatusCode::FORBIDDEN, "owner_only"),
            Self::NotYourCategory(_) => (StatusCode::FORBIDDEN, "not_your_category"),
            Self::ApiKeyNotAllowed => (StatusCode::FORBIDDEN, "api_key_not_allowed"),
            Self::MissingScope(_) => (StatusCode::FORBIDDEN, "missing_scope"),
            Self::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            Self::PayloadTooLarge(_) => (StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large"),
            Self::UnsupportedMediaType(_) => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type")
            }
            Self::ServiceUnavailable(_) => (StatusCode::SERVICE_UNAVAILABLE, "not_configured"),
            Self::Upstream(_) => (StatusCode::BAD_GATEWAY, "upstream_error"),
            Self::TooManyRequests => (StatusCode::TOO_MANY_REQUESTS, "too_many_requests"),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        if let Self::Internal(err) = &self {
            // Full detail goes to the server log only, never to the client.
            tracing::error!(error = ?err, "internal error");
        }
        let body = json!({ "error": { "code": code, "message": self.to_string() } });
        (status, Json(body)).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db_err) = &err {
            // PostgreSQL unique (23505), FK (23503) and RESTRICT (23001) violations.
            match db_err.kind() {
                sqlx::error::ErrorKind::UniqueViolation => {
                    return Self::Conflict("a record with this value already exists".into());
                }
                sqlx::error::ErrorKind::ForeignKeyViolation => {
                    return Self::Conflict(
                        "this record is still referenced by other records".into(),
                    );
                }
                _ if db_err.code().as_deref() == Some("23001") => {
                    return Self::Conflict(
                        "this record is still referenced by other records".into(),
                    );
                }
                _ => {}
            }
        }
        if matches!(err, sqlx::Error::RowNotFound) {
            return Self::NotFound("record");
        }
        Self::Internal(err.into())
    }
}

impl From<validator::ValidationErrors> for AppError {
    fn from(errs: validator::ValidationErrors) -> Self {
        let mut parts: Vec<String> = errs
            .field_errors()
            .iter()
            .map(|(field, errors)| {
                let msg = errors
                    .iter()
                    .filter_map(|e| e.message.as_ref().map(|m| m.to_string()))
                    .next()
                    .unwrap_or_else(|| "is invalid".to_string());
                format!("{field}: {msg}")
            })
            .collect();
        parts.sort();
        Self::Validation(parts.join("; "))
    }
}

impl From<axum::extract::multipart::MultipartError> for AppError {
    fn from(err: axum::extract::multipart::MultipartError) -> Self {
        let status = err.status();
        if status == StatusCode::PAYLOAD_TOO_LARGE {
            Self::PayloadTooLarge("upload is too large".into())
        } else {
            Self::BadRequest(format!("invalid multipart body: {}", err.body_text()))
        }
    }
}

impl From<axum::extract::rejection::JsonRejection> for AppError {
    fn from(rejection: axum::extract::rejection::JsonRejection) -> Self {
        use axum::extract::rejection::JsonRejection as R;
        match rejection {
            // Valid JSON, wrong shape: missing/unknown field, wrong type, …
            R::JsonDataError(e) => Self::Validation(e.body_text()),
            R::JsonSyntaxError(e) => Self::BadRequest(format!("invalid JSON: {}", e.body_text())),
            R::MissingJsonContentType(_) => {
                Self::BadRequest("send the body as JSON with Content-Type: application/json".into())
            }
            other => Self::BadRequest(other.body_text()),
        }
    }
}
