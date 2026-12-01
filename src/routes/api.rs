use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::products;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/hello", async || Json(json!({ "message": "Hello, world!" })));

    route.get("/products", products::index);
    route.post("/products", products::store);
}
