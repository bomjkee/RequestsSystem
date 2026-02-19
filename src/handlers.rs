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

fn validate_create_request(req: &CreateBookRequest) -> Result<(), String> {
    if req.title.trim().is_empty() {
        return Err("Title must not be empty".to_string());
    }

    if req.author.trim().is_empty() {
        return Err("Author must not be empty".to_string());
    }

    let current_year = chrono::Utc::now().year() as u16;
    if req.year < 1000 || req.year > current_year {
        return Err(format!("Year must be between 1000 and {}", current_year));
    }

    if req.pages == 0 {
        return Err("Pages must be greater than 0".to_string());
    }

    Ok(())
}

pub async fn list_books(
    State(store): State<BookStore>,
    Query(params): Query<BooksQueryParams>,
    Extension(RequestId(_request_id)): Extension<RequestId>,
) -> Result<Response, Response> {
    let mut books = store.get_all().await;

    if let Some(ref author_filter) = params.author {
        let filter_lower = author_filter.to_lowercase();
        books.retain(|b| b.author.to_lowercase().contains(&filter_lower));
    }
    if let Some(year_from) = params.year_from {
        books.retain(|b| b.year >= year_from);
    }
    if let Some(year_to) = params.year_to {
        books.retain(|b| b.year <= year_to);
    }

    if let Some(ref sort_by) = params.sort_by {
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

    Ok(Json(books).into_response())
}

pub async fn get_book(
    State(store): State<BookStore>,
    Path(id): Path<Uuid>,
    Extension(RequestId(request_id)): Extension<RequestId>,
) -> Result<Response, Response> {
    match store.get_by_id(id).await {
        Some(book) => Ok(Json(book).into_response()),
        None => Err(error_response(
            AppError::NotFound(format!("Book with id '{}' not found", id)),
            request_id,
        )),
    }
}

pub async fn create_book(
    State(store): State<BookStore>,
    Extension(RequestId(request_id)): Extension<RequestId>,
    body: Result<Json<CreateBookRequest>, JsonRejection>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(|rejection| {
        error_response(
            AppError::BadRequest(format!("Invalid request body: {}", rejection)),
            request_id,
        )
    })?;

    if let Err(msg) = validate_create_request(&body) {
        return Err(error_response(
            AppError::ValidationError(msg),
            request_id,
        ));
    }

    let book = Book {
        id: Uuid::new_v4(),
        title: body.title,
        author: body.author,
        year: body.year,
        pages: body.pages,
    };

    let created = store.insert(book).await;

    Ok((StatusCode::CREATED, Json(created)).into_response())
}
