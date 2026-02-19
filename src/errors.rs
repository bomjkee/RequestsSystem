use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error_code: String,
    pub message: String,
    pub request_id: String,
}

#[derive(Debug)]
pub enum AppError {
    NotFound(String),
    ValidationError(String),
    InternalError(String),
    BadRequest(String),
}

pub fn error_response(error: AppError, request_id: Uuid) -> Response {
    let (status, error_code, message) = match error {
        AppError::NotFound(msg) => (StatusCode::NOT_FOUND, "NOT_FOUND", msg),
        AppError::ValidationError(msg) => (StatusCode::BAD_REQUEST, "VALIDATION_ERROR", msg),
        AppError::InternalError(msg) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", msg),
        AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", msg),
    };

    let body = ErrorResponse {
        error_code: error_code.to_string(),
        message,
        request_id: request_id.to_string(),
    };

    (status, Json(body)).into_response()
}
