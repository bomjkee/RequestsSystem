use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::models::Book;

#[derive(Clone)]
pub struct BookStore {
    books: Arc<RwLock<HashMap<Uuid, Book>>>,
}

impl BookStore {
    pub fn new() -> Self {
        Self {
            books: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn get_all(&self) -> Vec<Book> {
        let books = self.books.read().await;
        books.values().cloned().collect()
    }

    pub async fn get_by_id(&self, id: Uuid) -> Option<Book> {
        let books = self.books.read().await;
        books.get(&id).cloned()
    }

    pub async fn insert(&self, book: Book) -> Book {
        let mut books = self.books.write().await;
        books.insert(book.id, book.clone());
        book
    }
}
