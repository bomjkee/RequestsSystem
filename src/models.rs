// models.rs — структуры данных нашей предметной области
//
// В Python ты бы использовал @dataclass или Pydantic-модель.
// В Rust структуры (struct) — это основной способ описать форму данных.
// #[derive(...)] автоматически генерирует реализации трейтов (интерфейсов):
//   - Serialize/Deserialize: конвертация в/из JSON (как json.dumps/loads)
//   - Clone: возможность копировать значение (в Rust копии не бесплатны!)
//   - Debug: печать через {:?} (как __repr__ в Python)

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Книга — основная сущность каталога.
///
/// `pub` перед каждым полем означает, что оно доступно из других модулей.
/// Без `pub` поле было бы приватным (доступно только внутри models.rs).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: Uuid,       // уникальный идентификатор (авто-генерация)
    pub title: String,   // название книги
    pub author: String,  // автор
    pub year: u16,       // год издания (u16 = беззнаковое целое 0..65535)
    pub pages: u16,      // количество страниц
}

/// Тело запроса для создания книги (POST /api/books).
///
/// Обрати внимание: здесь НЕТ поля `id` — сервер генерирует его сам.
/// Deserialize нужен чтобы axum мог распарсить JSON тело запроса в эту структуру.
#[derive(Debug, Deserialize)]
pub struct CreateBookRequest {
    pub title: String,
    pub author: String,
    pub year: u16,
    pub pages: u16,
}

/// Query-параметры для GET /api/books (фильтрация и сортировка).
///
/// Option<T> — это аналог Optional[str] в Python.
/// Если клиент не передал ?sort_by=..., значение будет None.
/// serde автоматически распарсит query string в эту структуру.
#[derive(Debug, Deserialize)]
pub struct BooksQueryParams {
    /// Поле для сортировки: "title", "author", "year", "pages"
    pub sort_by: Option<String>,
    /// Направление сортировки: "asc" или "desc" (по умолчанию "asc")
    pub sort_order: Option<String>,
    /// Фильтр по автору (подстрока, регистронезависимый)
    pub author: Option<String>,
    /// Фильтр: минимальный год
    pub year_from: Option<u16>,
    /// Фильтр: максимальный год
    pub year_to: Option<u16>,
}
