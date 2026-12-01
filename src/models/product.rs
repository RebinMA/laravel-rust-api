use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Electronics,
    Books,
    Clothing,
    Home,
    Sports,
    Toys,
    Food,
    Health,
}

#[model]
pub struct Product {
    pub id: u64,
    pub name: String,
    pub sku: String,
    pub price: Decimal,
    pub stock: u32,
    pub category: Category,
    pub description: Option<String>,
    #[serde(serialize_with = "laravel_timestamp")]
    pub created_at: Timestamp,
    #[serde(serialize_with = "laravel_timestamp")]
    pub updated_at: Timestamp,
}

// Matches Laravel PHP's JSON date format (microseconds, Z suffix) for the benchmark's parity contract...
fn laravel_timestamp<S: Serializer>(timestamp: &Timestamp, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&timestamp.strftime("%Y-%m-%dT%H:%M:%S%.6fZ"))
}

#[factory(Product)]
pub struct ProductFactory;

impl ProductFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Product> {
        create!(Product {
            name: fake.words(3),
            sku: fake.alphanumeric(9),
            price: fake.decimal(1..=999, 2),
            stock: fake.number(0..=1000) as u32,
            category: *fake.pick(&[Category::Books, Category::Electronics, Category::Toys]),
            description: fake.paragraph(),
        })
    }
}
