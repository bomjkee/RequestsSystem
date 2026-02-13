// handlers.rs — обработчики HTTP-эндпоинтов
//
// Каждый обработчик — это async-функция, которая принимает «экстракторы» (extractors)
// и возвращает ответ. Экстракторы — это способ axum «вытащить» данные из запроса:
//   - State(store)        → общее состояние приложения (наше хранилище)
//   - Query(params)       → параметры из query string (?sort_by=year)
//   - Path(id)            → параметр из пути (/api/books/{id})
//   - Json(body)          → тело запроса, распарсенное из JSON
//   - Extension(req_id)   → данные, добавленные middleware
//
// Это похоже на FastAPI в Python, где параметры функции автоматически парсятся:
//   @app.get("/items/{id}")
//   def get_item(id: int, db: Session = Depends(get_db)):
//       ...

use axum::extract::rejection::JsonRejection;
use axum::extract::{Extension, Json, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::Datelike;
use uuid::Uuid;

use crate::errors::{error_response, AppError};
use crate::middleware::RequestId;
use crate::models::{Book, BooksQueryParams, CreateBookRequest};
use crate::store::BookStore;

// ─────────────────────────────────────────────────────────────
// Валидация
// ─────────────────────────────────────────────────────────────

/// Проверяет данные для создания книги.
///
/// Возвращает Result<(), String>:
///   - Ok(())       — всё в порядке (пустой «успех», как None в Python)
///   - Err(String)  — описание ошибки
///
/// В Rust нет исключений. Вместо raise ValueError("...") мы возвращаем Err("...").
/// Вызывающий код ОБЯЗАН обработать оба варианта — компилятор не даст забыть.
fn validate_create_request(req: &CreateBookRequest) -> Result<(), String> {
    // .trim() убирает пробелы по краям, .is_empty() проверяет пустоту
    if req.title.trim().is_empty() {
        return Err("Title must not be empty".to_string());
    }

    if req.author.trim().is_empty() {
        return Err("Author must not be empty".to_string());
    }

    // Получаем текущий год для проверки
    let current_year = chrono::Utc::now().year() as u16;
    if req.year < 1000 || req.year > current_year {
        return Err(format!("Year must be between 1000 and {}", current_year));
    }

    if req.pages == 0 {
        return Err("Pages must be greater than 0".to_string());
    }

    Ok(())
}

// ─────────────────────────────────────────────────────────────
// GET /api/books — список всех книг
// ─────────────────────────────────────────────────────────────

/// Возвращает список книг с опциональной фильтрацией и сортировкой.
///
/// Тип возврата: Result<Response, Response>
///   - Ok(Response)  — успешный ответ (200 + JSON)
///   - Err(Response) — ответ с ошибкой (тоже валидный HTTP-ответ, но с кодом 4xx/5xx)
///
/// Axum вызовет эту функцию, автоматически извлекая State, Query и Extension из запроса.
pub async fn list_books(
    State(store): State<BookStore>,
    Query(params): Query<BooksQueryParams>,
    Extension(RequestId(_request_id)): Extension<RequestId>,
) -> Result<Response, Response> {
    let mut books = store.get_all().await;

    // ── Фильтрация ──
    // if let Some(ref x) = option — это способ «развернуть» Option.
    // ref означает: возьми ссылку на значение внутри Some, не забирай владение.
    if let Some(ref author_filter) = params.author {
        let filter_lower = author_filter.to_lowercase();
        // .retain() оставляет только элементы, для которых замыкание вернуло true.
        // |b| — это замыкание (лямбда в Python: lambda b: ...).
        books.retain(|b| b.author.to_lowercase().contains(&filter_lower));
    }
    if let Some(year_from) = params.year_from {
        books.retain(|b| b.year >= year_from);
    }
    if let Some(year_to) = params.year_to {
        books.retain(|b| b.year <= year_to);
    }

    // ── Сортировка ──
    if let Some(ref sort_by) = params.sort_by {
        // .as_deref() конвертирует Option<String> в Option<&str> для удобного сравнения
        let ascending = params.sort_order.as_deref() != Some("desc");

        books.sort_by(|a, b| {
            let cmp = match sort_by.as_str() {
                "title" => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                "author" => a.author.to_lowercase().cmp(&b.author.to_lowercase()),
                "year" => a.year.cmp(&b.year),
                "pages" => a.pages.cmp(&b.pages),
                _ => std::cmp::Ordering::Equal,
            };
            if ascending { cmp } else { cmp.reverse() }
        });
    }

    // Json(books) — сериализует Vec<Book> в JSON и возвращает с Content-Type: application/json
    Ok(Json(books).into_response())
}

// ─────────────────────────────────────────────────────────────
// GET /api/books/{id} — одна книга по идентификатору
// ─────────────────────────────────────────────────────────────

/// Возвращает книгу по UUID или ошибку 404.
///
/// Path(id) — axum парсит {id} из URL и пытается конвертировать в Uuid.
/// Если UUID невалидный (например, "abc"), axum автоматически вернёт 400.
pub async fn get_book(
    State(store): State<BookStore>,
    Path(id): Path<Uuid>,
    Extension(RequestId(request_id)): Extension<RequestId>,
) -> Result<Response, Response> {
    // match — это Rust'овый pattern matching (аналог match/case в Python 3.10+).
    // Some(book) — книга найдена, None — не найдена.
    match store.get_by_id(id).await {
        Some(book) => Ok(Json(book).into_response()),
        None => Err(error_response(
            AppError::NotFound(format!("Book with id '{}' not found", id)),
            request_id,
        )),
    }
}

// ─────────────────────────────────────────────────────────────
// POST /api/books — создание новой книги
// ─────────────────────────────────────────────────────────────

/// Создаёт новую книгу. Принимает JSON в теле запроса.
///
/// Обрати внимание на тип параметра body:
///   Result<Json<CreateBookRequest>, JsonRejection>
///
/// Это хитрый приём: вместо того чтобы axum сам обрабатывал ошибки парсинга JSON
/// (и возвращал свой формат ошибки), мы перехватываем ошибку и форматируем сами.
///
/// .map_err(|rejection| ...) — преобразует Err-вариант, оставляя Ok нетронутым.
/// ? (оператор вопроса) — если Result это Err, немедленно возвращает Err из функции.
///   Это как `if err: return err` в Go, но короче и безопаснее.
pub async fn create_book(
    State(store): State<BookStore>,
    Extension(RequestId(request_id)): Extension<RequestId>,
    body: Result<Json<CreateBookRequest>, JsonRejection>,
) -> Result<Response, Response> {
    // Перехватываем ошибку парсинга JSON и оборачиваем в наш формат
    let Json(body) = body.map_err(|rejection| {
        error_response(
            AppError::BadRequest(format!("Invalid request body: {}", rejection)),
            request_id,
        )
    })?;

    // Валидируем данные
    if let Err(msg) = validate_create_request(&body) {
        return Err(error_response(
            AppError::ValidationError(msg),
            request_id,
        ));
    }

    // Создаём книгу с автоматически сгенерированным UUID
    let book = Book {
        id: Uuid::new_v4(),
        title: body.title,
        author: body.author,
        year: body.year,
        pages: body.pages,
    };

    let created = store.insert(book).await;

    // Возвращаем 201 Created + JSON с созданной книгой (включая сгенерированный id)
    Ok((StatusCode::CREATED, Json(created)).into_response())
}
