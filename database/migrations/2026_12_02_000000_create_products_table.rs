use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("products", |table| {
            table.id();
            table.string("name");
            table.string("sku").length(64).index();
            table.decimal("price", 10, 2);
            table.integer("stock").unsigned();
            table.string("category").length(50).index();
            table.text("description").nullable();
            table.timestamps();
        })
        .await
}
