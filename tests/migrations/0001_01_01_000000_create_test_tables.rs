use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.big_integer("tenant_id");
            table.string("title");
            table.string("slug");
            table.timestamps();
            table.unique(["tenant_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("authors", |table| {
            table.id();
            table.string("first_name");
            table.string("last_name");
            table.string("handle").nullable().unique();
        })
        .await
}
