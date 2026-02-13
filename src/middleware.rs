// middleware.rs — конвейер обработки запросов (request processing pipeline)
//
// Middleware (промежуточные обработчики) — это «слои луковицы» вокруг обработчика запроса.
// Каждый слой может:
//   1. Сделать что-то ДО передачи запроса дальше
//   2. Передать запрос следующему слою через next.run(request).await
//   3. Сделать что-то ПОСЛЕ получения ответа
//
// Порядок выполнения (представь луковицу):
//   Запрос → [CatchPanic → [RequestId → [Logging → [Timing → Обработчик]]]]
//   Ответ  ← [CatchPanic ← [RequestId ← [Logging ← [Timing ← Обработчик]]]]
//
// В Python это похоже на middleware в Django или Starlette.

use axum::body::Body;
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use http::Response as HttpResponse;
use std::time::Instant;
use tower_http::catch_panic::ResponseForPanic;
use uuid::Uuid;

// ─────────────────────────────────────────────────────────────
// RequestId — структура для хранения уникального ID запроса
// ─────────────────────────────────────────────────────────────

/// Уникальный идентификатор запроса.
/// Хранится в «расширениях» (extensions) запроса — это type-safe словарь,
/// прикреплённый к каждому HTTP-запросу. Любой обработчик может его достать.
///
/// #[derive(Clone)] нужен, чтобы axum мог извлечь копию из extensions.
#[derive(Clone, Debug)]
pub struct RequestId(pub Uuid);

// ─────────────────────────────────────────────────────────────
// Middleware 1: генерация request_id
// ─────────────────────────────────────────────────────────────

/// Генерирует уникальный UUID для каждого входящего запроса.
///
/// `mut request` — мы берём владение запросом и модифицируем его (добавляем расширение).
/// `next: Next` — следующий слой в конвейере. Вызываем next.run(request), чтобы передать дальше.
///
/// В Python это выглядело бы примерно так:
/// ```python
/// async def request_id_middleware(request, call_next):
///     request.state.request_id = uuid4()
///     response = await call_next(request)
///     response.headers["x-request-id"] = str(request.state.request_id)
///     return response
/// ```
pub async fn request_id_middleware(mut request: Request, next: Next) -> Response {
    let request_id = Uuid::new_v4();

    // Вставляем RequestId в extensions запроса
    request.extensions_mut().insert(RequestId(request_id));

    // Передаём запрос дальше по конвейеру и получаем ответ
    let mut response = next.run(request).await;

    // Добавляем request_id в заголовок ответа — клиент сможет его увидеть
    response.headers_mut().insert(
        "x-request-id",
        request_id.to_string().parse().unwrap(),
    );

    response
}

// ─────────────────────────────────────────────────────────────
// Middleware 2: логирование запросов и ответов
// ─────────────────────────────────────────────────────────────

/// Логирует информацию о каждом запросе и ответе.
///
/// Обрати внимание: мы клонируем method и path ПЕРЕД вызовом next.run(),
/// потому что next.run(request) ЗАБИРАЕТ request (ownership transfer).
/// В Rust значение можно передать только один раз — это предотвращает use-after-free баги.
///
/// tracing::info!() — структурированное логирование.
/// method = %method означает: записать поле method, отформатировав через Display трейт.
pub async fn logging_middleware(request: Request, next: Next) -> Response {
    // Сохраняем данные ДО передачи запроса (потом request будет «съеден»)
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let request_id = request
        .extensions()
        .get::<RequestId>()
        .map(|r| r.0.to_string())
        .unwrap_or_else(|| "unknown".to_string());

    tracing::info!(
        request_id = %request_id,
        method = %method,
        path = %path,
        "Incoming request"  // это основное сообщение лога
    );

    // Передаём запрос дальше
    let response = next.run(request).await;

    let status = response.status().as_u16();
    tracing::info!(
        request_id = %request_id,
        method = %method,
        path = %path,
        status = status,
        "Request completed"
    );

    response
}

// ─────────────────────────────────────────────────────────────
// Middleware 3: замер времени выполнения
// ─────────────────────────────────────────────────────────────

/// Измеряет время обработки запроса и записывает его в журнал.
///
/// Instant::now() — монотонные часы (не зависят от системного времени).
/// Аналог time.perf_counter() в Python.
/// .elapsed() — возвращает Duration (разницу между now() и моментом создания).
pub async fn timing_middleware(request: Request, next: Next) -> Response {
    let request_id = request
        .extensions()
        .get::<RequestId>()
        .map(|r| r.0.to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let start = Instant::now();

    let response = next.run(request).await;

    let duration = start.elapsed();
    tracing::info!(
        request_id = %request_id,
        duration_ms = duration.as_micros() as u64,  // микросекунды для точности
        "Request timing (microseconds)"
    );

    response
}

// ─────────────────────────────────────────────────────────────
// Обработчик паник (для CatchPanicLayer)
// ─────────────────────────────────────────────────────────────

/// Если где-то в коде произойдёт panic! (аналог необработанного исключения),
/// CatchPanicLayer перехватит его и вызовет этот обработчик.
/// Мы возвращаем JSON в нашем едином формате, а не стандартную HTML-страницу ошибки.
///
/// ResponseForPanic — трейт из tower-http. Трейт — это как абстрактный класс / протокол
/// в Python: мы обещаем реализовать метод response_for_panic.
#[derive(Clone)]
pub struct JsonPanicHandler;

impl ResponseForPanic for JsonPanicHandler {
    type ResponseBody = Body;

    fn response_for_panic(
        &mut self,
        _err: Box<dyn std::any::Any + Send + 'static>,
    ) -> HttpResponse<Self::ResponseBody> {
        let body = serde_json::json!({
            "error_code": "INTERNAL_ERROR",
            "message": "Internal server error",
            "request_id": "unknown"
        });

        HttpResponse::builder()
            .status(500)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }
}
