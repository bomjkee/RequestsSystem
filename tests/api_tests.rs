use reqwest::Client;
use serde_json::Value;

const BASE_URL: &str = "http://localhost:3000";

fn api_client() -> Client {
    Client::new()
}

async fn create_test_book(client: &Client, title: &str, author: &str, year: u16, pages: u16) -> Value {
    let response = client
        .post(format!("{}/api/books", BASE_URL))
        .json(&serde_json::json!({
            "title": title,
            "author": author,
            "year": year,
            "pages": pages
        }))
        .send()
        .await
        .expect("Failed to send request");

    response.json::<Value>().await.expect("Failed to parse response JSON")
}

#[tokio::test]
async fn test_list_books_empty() {
    let client = api_client();

    let response = client
        .get(format!("{}/api/books", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 200, "Expected 200 OK for empty book list");

    let body: Value = response.json().await.expect("Failed to parse JSON");
    assert!(body.is_array(), "Response body should be a JSON array");
}

#[tokio::test]
async fn test_create_book() {
    let client = api_client();

    let response = client
        .post(format!("{}/api/books", BASE_URL))
        .json(&serde_json::json!({
            "title": "The Rust Programming Language",
            "author": "Steve Klabnik",
            "year": 2019,
            "pages": 560
        }))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 201, "Expected 201 Created");

    let book: Value = response.json().await.expect("Failed to parse JSON");

    assert_eq!(book["title"].as_str().unwrap(), "The Rust Programming Language");
    assert_eq!(book["author"].as_str().unwrap(), "Steve Klabnik");
    assert_eq!(book["year"].as_u64().unwrap(), 2019);
    assert_eq!(book["pages"].as_u64().unwrap(), 560);
    assert!(book["id"].is_string(), "Book should have a string id");
    assert!(!book["id"].as_str().unwrap().is_empty(), "Book id should not be empty");
}

#[tokio::test]
async fn test_create_book_empty_title() {
    let client = api_client();

    let response = client
        .post(format!("{}/api/books", BASE_URL))
        .json(&serde_json::json!({
            "title": "",
            "author": "Author",
            "year": 2020,
            "pages": 100
        }))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 400, "Expected 400 for empty title");

    let body: Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(body["error_code"].as_str().unwrap(), "VALIDATION_ERROR");
    assert!(
        body["message"].as_str().unwrap().contains("Title"),
        "Error message should mention 'Title'"
    );
}

#[tokio::test]
async fn test_create_book_invalid_year() {
    let client = api_client();

    let response = client
        .post(format!("{}/api/books", BASE_URL))
        .json(&serde_json::json!({
            "title": "Future Book",
            "author": "Author",
            "year": 3000,
            "pages": 100
        }))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 400, "Expected 400 for invalid year");

    let body: Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(body["error_code"].as_str().unwrap(), "VALIDATION_ERROR");
}

#[tokio::test]
async fn test_create_book_invalid_json() {
    let client = api_client();

    let response = client
        .post(format!("{}/api/books", BASE_URL))
        .header("Content-Type", "application/json")
        .body(r#"{"title": "incomplete"#)
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 400, "Expected 400 for invalid JSON");

    let body: Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(body["error_code"].as_str().unwrap(), "BAD_REQUEST");
}

#[tokio::test]
async fn test_create_book_zero_pages() {
    let client = api_client();

    let response = client
        .post(format!("{}/api/books", BASE_URL))
        .json(&serde_json::json!({
            "title": "Zero Pages Book",
            "author": "Author",
            "year": 2020,
            "pages": 0
        }))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 400, "Expected 400 for 0 pages");

    let body: Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(body["error_code"].as_str().unwrap(), "VALIDATION_ERROR");
    assert!(body["message"].as_str().unwrap().contains("Pages"));
}

#[tokio::test]
async fn test_get_book_by_id() {
    let client = api_client();

    let created = create_test_book(&client, "Test Book", "Test Author", 2020, 200).await;
    let book_id = created["id"].as_str().unwrap();

    let response = client
        .get(format!("{}/api/books/{}", BASE_URL, book_id))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 200, "Expected 200 OK");

    let book: Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(book["id"].as_str().unwrap(), book_id);
    assert_eq!(book["title"].as_str().unwrap(), "Test Book");
}

#[tokio::test]
async fn test_get_book_not_found() {
    let client = api_client();

    let response = client
        .get(format!("{}/api/books/00000000-0000-0000-0000-000000000000", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 404, "Expected 404 Not Found");

    let body: Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(body["error_code"].as_str().unwrap(), "NOT_FOUND");
}

#[tokio::test]
async fn test_get_book_invalid_id() {
    let client = api_client();

    let response = client
        .get(format!("{}/api/books/not-a-uuid", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 400, "Expected 400 for invalid UUID");
}

#[tokio::test]
async fn test_filter_by_author() {
    let client = api_client();

    create_test_book(&client, "Unique Alpha Book", "UniqueAlphaAuthor", 2020, 100).await;
    create_test_book(&client, "Unique Beta Book", "UniqueBetaAuthor", 2021, 200).await;

    let response = client
        .get(format!("{}/api/books?author=UniqueAlpha", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 200);

    let books: Vec<Value> = response.json().await.expect("Failed to parse JSON");

    assert!(!books.is_empty(), "Should find at least one book");
    for book in &books {
        let author = book["author"].as_str().unwrap().to_lowercase();
        assert!(
            author.contains("uniquealpha"),
            "Filtered book author '{}' should contain 'uniquealpha'", author
        );
    }
}

#[tokio::test]
async fn test_sort_by_year() {
    let client = api_client();

    create_test_book(&client, "Sort Old Book", "SortAuthor", 1990, 100).await;
    create_test_book(&client, "Sort New Book", "SortAuthor", 2023, 200).await;

    let response = client
        .get(format!("{}/api/books?sort_by=year&sort_order=asc", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 200);

    let books: Vec<Value> = response.json().await.expect("Failed to parse JSON");
    assert!(books.len() >= 2, "Should have at least 2 books");

    for i in 1..books.len() {
        let prev_year = books[i - 1]["year"].as_u64().unwrap();
        let curr_year = books[i]["year"].as_u64().unwrap();
        assert!(
            prev_year <= curr_year,
            "Books should be sorted by year ascending: {} should be <= {}", prev_year, curr_year
        );
    }
}

#[tokio::test]
async fn test_sort_by_year_desc() {
    let client = api_client();

    let response = client
        .get(format!("{}/api/books?sort_by=year&sort_order=desc", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 200);

    let books: Vec<Value> = response.json().await.expect("Failed to parse JSON");

    if books.len() >= 2 {
        for i in 1..books.len() {
            let prev_year = books[i - 1]["year"].as_u64().unwrap();
            let curr_year = books[i]["year"].as_u64().unwrap();
            assert!(
                prev_year >= curr_year,
                "Books should be sorted by year descending: {} should be >= {}", prev_year, curr_year
            );
        }
    }
}

#[tokio::test]
async fn test_filter_by_year_range() {
    let client = api_client();

    create_test_book(&client, "Year Range Book", "YearAuthor", 2015, 150).await;

    let response = client
        .get(format!("{}/api/books?year_from=2010&year_to=2020", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    assert_eq!(response.status(), 200);

    let books: Vec<Value> = response.json().await.expect("Failed to parse JSON");

    for book in &books {
        let year = book["year"].as_u64().unwrap();
        assert!(
            year >= 2010 && year <= 2020,
            "Book year {} should be between 2010 and 2020", year
        );
    }
}

#[tokio::test]
async fn test_request_id_header() {
    let client = api_client();

    let response = client
        .get(format!("{}/api/books", BASE_URL))
        .send()
        .await
        .expect("Failed to send request");

    let request_id = response
        .headers()
        .get("x-request-id")
        .expect("Response should have x-request-id header");

    let request_id_str = request_id.to_str().unwrap();

    assert_eq!(request_id_str.len(), 36, "Request ID should be a UUID (36 chars)");
    assert!(
        request_id_str.contains('-'),
        "Request ID should contain dashes (UUID format)"
    );
}

#[tokio::test]
async fn test_create_book_wrong_content_type() {
    let client = api_client();

    let response = client
        .post(format!("{}/api/books", BASE_URL))
        .header("Content-Type", "text/plain")
        .body("this is not json")
        .send()
        .await
        .expect("Failed to send request");

    let status = response.status().as_u16();
    assert!(
        status == 400 || status == 415,
        "Expected 400 or 415, got {}", status
    );
}
