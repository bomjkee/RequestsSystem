// store.rs — хранилище данных в памяти процесса
//
// Это наша «база данных» — HashMap (словарь), обёрнутый в потокобезопасные обёртки.
//
// ЗАЧЕМ Arc<RwLock<...>>?
//
// В Python есть GIL (Global Interpreter Lock), который защищает данные автоматически.
// В Rust GIL нет — мы ЯВНО говорим компилятору, как защищаем данные от гонок:
//
// Arc (Atomic Reference Counted) — потокобезопасный подсчёт ссылок.
//   Позволяет нескольким потокам «владеть» одними и теми же данными.
//   Аналог: представь, что у тебя один учебник, но несколько человек держат ссылку на него.
//   Arc считает, сколько ссылок осталось, и удаляет данные, когда последняя ссылка исчезает.
//
// RwLock (Read-Write Lock) — замок чтения-записи.
//   - .read().await  → разделяемый доступ (много потоков читают одновременно)
//   - .write().await → эксклюзивный доступ (только один поток пишет)
//   Это как библиотечный зал: читать книгу могут все одновременно,
//   но редактировать каталог — только библиотекарь, и в это время никто не читает.
//
// Мы используем tokio::sync::RwLock (не std::sync::RwLock),
// потому что наши обработчики — async-функции, и блокирующий замок заморозил бы поток.

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::models::Book;

/// Хранилище книг. Clone на BookStore не копирует данные —
/// он лишь увеличивает счётчик ссылок в Arc (дёшево, O(1)).
/// Это позволяет axum передавать одно хранилище во все обработчики.
#[derive(Clone)]
pub struct BookStore {
    // Приватное поле: HashMap<Uuid, Book> обёрнут в RwLock и Arc
    books: Arc<RwLock<HashMap<Uuid, Book>>>,
}

impl BookStore {
    /// Создать пустое хранилище.
    /// Self — это алиас для BookStore (как self.__class__ в Python).
    pub fn new() -> Self {
        Self {
            books: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Получить все книги.
    /// .read().await — берём замок на чтение (другие читатели не блокируются).
    /// .values() — итератор по значениям HashMap.
    /// .cloned() — клонируем каждую Book, чтобы вернуть собственные копии.
    /// .collect() — собираем итератор в Vec<Book>.
    pub async fn get_all(&self) -> Vec<Book> {
        let books = self.books.read().await;
        books.values().cloned().collect()
    }

    /// Получить одну книгу по ID.
    /// Возвращает Option<Book>: Some(book) если нашли, None если нет.
    /// Option — это аналог того, что в Python функция может вернуть None.
    /// Но в Rust компилятор ЗАСТАВИТ тебя обработать случай None — забыть невозможно.
    pub async fn get_by_id(&self, id: Uuid) -> Option<Book> {
        let books = self.books.read().await;
        books.get(&id).cloned()
    }

    /// Добавить книгу в хранилище.
    /// .write().await — берём замок на запись (эксклюзивный доступ).
    /// `mut` перед `books` означает, что мы собираемся менять данные.
    pub async fn insert(&self, book: Book) -> Book {
        let mut books = self.books.write().await;
        books.insert(book.id, book.clone());
        book
    }
}
