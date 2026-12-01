use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Category, Product};

#[laravel::query]
pub struct ProductFilters {
    category: Option<Category>,
}

#[laravel::input(fills = Product)]
#[validate(anyone)]
pub struct StoreProduct {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(64))]
    sku: String,
    #[validate(required, min_value(0))]
    price: Decimal,
    #[validate(required, min_value(0))]
    stock: u32,
    #[validate(required)]
    category: Category,
    #[validate(max_length(2000))]
    description: Option<String>,
}

pub async fn index(Query(filters): Query<ProductFilters>) -> laravel::Result<Json<Vec<Product>>> {
    let Some(category) = filters.category else {
        invalid!(category => "The selected category is invalid.");
    };

    let products = Product::query()
        .filter(Product::category.eq(category))
        .order_by(Product::id.asc())
        .limit(20)
        .get()
        .await?;

    Ok(Json(products))
}

pub async fn store(Valid(input): Valid<StoreProduct>) -> laravel::Result<Response> {
    let product = create!(Product { ..input }).await?;

    Ok(Json(product).with_status(StatusCode::CREATED))
}
