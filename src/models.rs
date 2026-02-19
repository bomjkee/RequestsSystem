use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: Uuid,
    pub title: String,
    pub author: String,
    pub year: u16,
    pub pages: u16,
}

#[derive(Debug, Deserialize)]
pub struct CreateBookRequest {
    pub title: String,
    pub author: String,
    pub year: u16,
    pub pages: u16,
}

#[derive(Debug, Deserialize)]
pub struct BooksQueryParams {
    pub sort_by: Option<String>,
    pub sort_order: Option<String>,
    pub author: Option<String>,
    pub year_from: Option<u16>,
    pub year_to: Option<u16>,
}
