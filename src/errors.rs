// errors.rs — единый формат ошибок для всего API
//
// Главная идея: любая ошибка, которую возвращает сервер, имеет одинаковую форму.
// Клиент всегда получает JSON с полями error_code, message и request_id.
// request_id позволяет найти запись в журнале (логах) — это важно для отладки.
//
// В Python ты бы поднял исключение (raise HTTPException).
// В Rust исключений нет — вместо них используется тип Result<Ok, Err>.
// Мы определяем свой enum ошибок и учим axum превращать его в HTTP-ответ.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use uuid::Uuid;

/// Единый формат тела ответа об ошибке.
/// Клиент всегда получает JSON именно такой структуры.
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error_code: String,
    pub message: String,
    pub request_id: String,
}

/// Перечисление (enum) всех возможных ошибок приложения.
///
/// Enum в Rust — это не просто набор констант (как в Python Enum).
/// Каждый вариант может нести данные внутри себя (здесь — String с описанием).
/// Это называется «алгебраический тип данных» или «tagged union».
#[derive(Debug)]
pub enum AppError {
    /// Элемент не найден (404)
    NotFound(String),
    /// Ошибка валидации входных данных (400)
    ValidationError(String),
    /// Внутренняя ошибка сервера (500)
    InternalError(String),
    /// Невалидный JSON в теле запроса (400)
    BadRequest(String),
}

/// Функция-помощник: превращает AppError + request_id в готовый HTTP-ответ.
///
/// match — это аналог match/case в Python 3.10+, но мощнее:
/// компилятор Rust ЗАСТАВЛЯЕТ обработать ВСЕ варианты enum.
/// Если добавить новый вариант в AppError и забыть его здесь — код не скомпилируется.
pub fn error_response(error: AppError, request_id: Uuid) -> Response {
    // Деструктуризация: для каждого варианта определяем HTTP-статус, код и сообщение
    let (status, error_code, message) = match error {
        AppError::NotFound(msg) => (StatusCode::NOT_FOUND, "NOT_FOUND", msg),
        AppError::ValidationError(msg) => (StatusCode::BAD_REQUEST, "VALIDATION_ERROR", msg),
        AppError::InternalError(msg) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", msg),
        AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", msg),
    };

    // Собираем тело ответа
    let body = ErrorResponse {
        error_code: error_code.to_string(),
        message,
        request_id: request_id.to_string(),
    };

    // (StatusCode, Json(body)) — кортеж, который axum умеет превращать в Response.
    // .into_response() — метод трейта IntoResponse, преобразует в полноценный HTTP-ответ.
    (status, Json(body)).into_response()
}
