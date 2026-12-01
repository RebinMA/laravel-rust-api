use app::models::{Category, Product};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

const PRODUCT_KEYS: [&str; 9] = [
    "id",
    "name",
    "sku",
    "price",
    "stock",
    "category",
    "description",
    "created_at",
    "updated_at",
];

fn bench_body() -> Value {
    json!({
        "name": "Bench Product",
        "sku": "BENCH-001",
        "price": "49.99",
        "stock": 10,
        "category": "books",
        "description": "Created by the load test.",
    })
}

fn assert_product_shape(product: &Value) {
    let object = product.as_object().expect("product is a JSON object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut expected = PRODUCT_KEYS.to_vec();
    expected.sort_unstable();
    assert_eq!(keys, expected);

    assert!(product["id"].is_u64());
    assert!(product["name"].is_string());
    assert!(product["sku"].is_string());
    let price = product["price"].as_str().expect("price is a string");
    assert!(
        price.split_once('.').is_some_and(|(_, cents)| cents.len() == 2),
        "price {price} has 2 decimals"
    );
    assert!(product["stock"].is_u64());
    assert!(product["category"].is_string());
    assert!(product["description"].is_string() || product["description"].is_null());

    for key in ["created_at", "updated_at"] {
        let timestamp = product[key].as_str().expect("timestamp is a string");
        assert_eq!(
            timestamp.len(),
            "2025-01-01T00:00:00.000000Z".len(),
            "{key} = {timestamp}"
        );
        assert!(
            timestamp.ends_with('Z') && timestamp.as_bytes()[10] == b'T',
            "{key} = {timestamp}"
        );
    }
}

#[laravel::test]
async fn it_says_hello(app: Application) {
    app.get("/api/hello")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "message": "Hello, world!" }));
}

#[laravel::test]
async fn it_lists_the_first_20_products_of_a_category_ordered_by_id(app: Application) {
    Product::factory().count(25).create().await.unwrap();
    for _ in 0..25 {
        create!(Product::factory() { category: Category::Books }).await.unwrap();
    }

    let response = app.get("/api/products?category=books").await;
    response.assert_ok().assert_json_count(20);

    let products = response.json();
    let products = products.as_array().unwrap();
    let ids: Vec<u64> = products.iter().map(|product| product["id"].as_u64().unwrap()).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted);

    for product in products {
        assert_eq!(product["category"], "books");
        assert_product_shape(product);
    }
}

#[laravel::test]
async fn it_rejects_a_missing_category(app: Application) {
    app.get("/api/products")
        .await
        .assert_unprocessable()
        .assert_invalid(&["category"]);
}

#[laravel::test]
async fn it_rejects_an_unknown_category(app: Application) {
    app.get("/api/products?category=weapons")
        .await
        .assert_unprocessable()
        .assert_invalid(&["category"]);
}

#[laravel::test]
async fn it_creates_a_product(app: Application) {
    let response = app.post("/api/products").json(bench_body()).await;

    response.assert_created().assert_json(json!({
        "name": "Bench Product",
        "sku": "BENCH-001",
        "price": "49.99",
        "stock": 10,
        "category": "books",
        "description": "Created by the load test.",
    }));
    assert_product_shape(&response.json());

    app.assert_database_has("products", json!({ "sku": "BENCH-001", "name": "Bench Product" }))
        .await;
}

#[laravel::test]
async fn it_allows_the_same_sku_twice(app: Application) {
    app.post("/api/products").json(bench_body()).await.assert_created();
    app.post("/api/products").json(bench_body()).await.assert_created();
}

#[laravel::test]
async fn it_returns_every_key_when_description_is_omitted(app: Application) {
    let mut body = bench_body();
    body.as_object_mut().unwrap().remove("description");

    let response = app.post("/api/products").json(body).await;

    response.assert_created();
    assert_product_shape(&response.json());
    assert!(response.json()["description"].is_null());
}

#[laravel::test]
async fn it_rejects_invalid_input(app: Application) {
    app.post("/api/products")
        .json(json!({
            "name": "a".repeat(256),
            "sku": "b".repeat(65),
            "price": -1,
            "stock": 1.5,
            "category": "weapons",
            "description": "c".repeat(2001),
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name", "sku", "price", "stock", "category", "description"]);

    app.assert_database_empty("products").await;
}

#[laravel::test]
async fn it_requires_the_mandatory_fields(app: Application) {
    app.post("/api/products")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name", "sku", "price", "stock", "category"])
        .assert_valid(&["description"]);
}
