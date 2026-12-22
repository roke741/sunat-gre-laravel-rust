use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("despatch_advices", |table| {
            table.id();
            table.string("type");
            table.string("type_code").length(2);
            table.string("series").length(4);
            table.integer("number");
            table.date("issue_date");
            table.jsonb("input");
            table.string("input_hash").length(64).index();
            table.string("status").length(32);
            table.string("signed_xml_path");
            table.string("digest_value");
            table.string("sunat_ticket").nullable();
            table.string("sunat_response_code").nullable();
            table.text("sunat_description").nullable();
            table.jsonb("sunat_notes").default("[]");
            table.string("cdr_path").nullable();
            table.text("error").nullable();
            table.timestamps();
            table.unique(["type_code", "series", "number"]);
        })
        .await
}
