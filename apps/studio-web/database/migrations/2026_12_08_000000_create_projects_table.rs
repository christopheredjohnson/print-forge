use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("projects", |table| {
            table.string("id").length(64).primary();
            table.string("name");
            table.string("kind").nullable();
            table.json("document");
            table.timestamps();

            table.index(["updated_at"]);
        })
        .await
}
