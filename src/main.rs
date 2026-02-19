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

pub fn app(store: BookStore) -> Router {
    Router::new()
        .route("/api/books", get(list_books).post(create_book))
        .route("/api/books/{id}", get(get_book))
        .with_state(store)
        .layer(axum_middleware::from_fn(timing_middleware))
        .layer(axum_middleware::from_fn(logging_middleware))
        .layer(axum_middleware::from_fn(request_id_middleware))
        .layer(CatchPanicLayer::custom(JsonPanicHandler))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    tracing::info!("Starting library catalog server...");

    let store = BookStore::new();
    let app = app(store);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("Failed to bind to port 3000");

    tracing::info!("Listening on http://localhost:3000");

    axum::serve(listener, app)
        .await
        .expect("Server error");
}
