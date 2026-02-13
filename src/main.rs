// main.rs — точка входа, сборка роутера, подключение middleware, запуск сервера
//
// Здесь мы собираем всё воедино:
//   1. Объявляем модули (mod) — так Rust узнаёт о файлах проекта
//   2. Настраиваем логирование
//   3. Создаём хранилище
//   4. Собираем Router с маршрутами и middleware
//   5. Запускаем HTTP-сервер
//
// В Python это было бы:
//   app = FastAPI()
//   app.add_middleware(...)
//   app.include_router(...)
//   uvicorn.run(app, host="0.0.0.0", port=3000)

// ─────────────────────────────────────────────────────────────
// Объявление модулей
// ─────────────────────────────────────────────────────────────
// `mod xxx;` говорит компилятору: «найди файл src/xxx.rs и подключи его».
// `pub mod` — модуль публичный (доступен из тестов и других крейтов).
// Без `pub` модуль приватный (доступен только внутри main.rs).

pub mod errors;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod store;

use axum::middleware as axum_middleware;
use axum::routing::get;
use axum::Router;
use tower_http::catch_panic::CatchPanicLayer;
use tracing_subscriber::EnvFilter;

use crate::handlers::{create_book, get_book, list_books};
use crate::middleware::{
    logging_middleware, request_id_middleware, timing_middleware, JsonPanicHandler,
};
use crate::store::BookStore;

// ─────────────────────────────────────────────────────────────
// Сборка приложения
// ─────────────────────────────────────────────────────────────

/// Создаёт Router со всеми маршрутами и middleware.
///
/// Вынесено в отдельную pub-функцию, чтобы интеграционные тесты могли
/// создать приложение без запуска реального сервера.
///
/// ПОРЯДОК .layer() ВАЖЕН!
/// Последний .layer() — самый внешний (выполняется первым при входящем запросе).
/// Представь матрёшку:
///   Запрос → CatchPanic → RequestId → Logging → Timing → Обработчик
///   Ответ  ← CatchPanic ← RequestId ← Logging ← Timing ← Обработчик
pub fn app(store: BookStore) -> Router {
    Router::new()
        // ── Маршруты ──
        // get(list_books) — при GET-запросе вызвать list_books
        // post(create_book) — при POST-запросе вызвать create_book
        .route("/api/books", get(list_books).post(create_book))
        // {id} — параметр пути, axum передаст его в Path(id) экстрактор
        .route("/api/books/{id}", get(get_book))
        // ── Общее состояние ──
        // .with_state() делает BookStore доступным через State(store) в обработчиках
        .with_state(store)
        // ── Middleware (снизу вверх = от внутреннего к внешнему) ──
        .layer(axum_middleware::from_fn(timing_middleware))
        .layer(axum_middleware::from_fn(logging_middleware))
        .layer(axum_middleware::from_fn(request_id_middleware))
        .layer(CatchPanicLayer::custom(JsonPanicHandler))
}

// ─────────────────────────────────────────────────────────────
// Запуск сервера
// ─────────────────────────────────────────────────────────────

/// #[tokio::main] — процедурный макрос, который:
///   1. Создаёт многопоточный tokio runtime
///   2. Запускает нашу async main() внутри него
///
/// Без этого макроса пришлось бы писать:
///   fn main() {
///       tokio::runtime::Runtime::new().unwrap().block_on(async { ... });
///   }
///
/// Аналог в Python: asyncio.run(main())
#[tokio::main]
async fn main() {
    // Инициализация логирования.
    // EnvFilter позволяет управлять уровнем через переменную окружения RUST_LOG.
    // Пример: RUST_LOG=debug cargo run — покажет debug-сообщения.
    // По умолчанию: info (обычные сообщения, без мусора).
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    tracing::info!("Starting library catalog server...");

    // Создаём хранилище (пустой каталог книг)
    let store = BookStore::new();

    // Собираем приложение
    let app = app(store);

    // Привязываемся к TCP-сокету.
    // "0.0.0.0:3000" — слушаем на всех интерфейсах, порт 3000.
    // .await — ждём завершения асинхронной привязки.
    // .expect("...") — если ошибка, завершаем программу с сообщением (аналог assert в Python).
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("Failed to bind to port 3000");

    tracing::info!("Listening on http://localhost:3000");

    // Запускаем сервер. axum::serve — бесконечный цикл обработки запросов.
    axum::serve(listener, app)
        .await
        .expect("Server error");
}
