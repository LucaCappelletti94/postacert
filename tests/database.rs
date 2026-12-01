//! Every column mapping stores in a text column of each `diesel` backend, `CertificationData` also in an `xml` column on
//! `PostgreSQL`, loads back equal to the value stored, and filters by value.
//!
//! The `PostgreSQL`, `MySQL` and `MariaDB` tests connect to the scratch database named by `POSTACERT_POSTGRES_URL`,
//! `POSTACERT_MYSQL_URL` and `POSTACERT_MARIADB_URL`.
#![cfg(feature = "diesel")]
#![expect(
    clippy::expect_used,
    reason = "test code: the expect message names the failing step"
)]

use diesel::prelude::*;
use postacert::{
    CertificationData, ErrorCode, Kind, MessageId, MessageKind, ReceiptKind, RecipientKind,
};

diesel::table! {
    /// The certification data of one receipt and the values read from it, each in a text column.
    receipts (id) {
        /// The row key.
        id -> Integer,
        /// The `tipo` of `postacert`.
        kind -> Text,
        /// What the message is.
        message_kind -> Text,
        /// The `errore` of `postacert`.
        error -> Text,
        /// The `tipo` of the first `destinatari`.
        recipient_kind -> Text,
        /// The `identificativo`.
        identifier -> Text,
        /// The `msgid`.
        message_id -> Nullable<Text>,
        /// The `tipo` of `ricevuta`.
        receipt -> Nullable<Text>,
        /// The whole `daticert.xml`.
        data -> Text,
    }
}

#[cfg(feature = "diesel-postgres")]
diesel::table! {
    use diesel::sql_types::Integer;
    use postacert::diesel::Xml;

    /// The certification data of one receipt in a `PostgreSQL` `xml` column.
    xml_receipts (id) {
        /// The row key.
        id -> Integer,
        /// The whole `daticert.xml`.
        data -> Xml,
    }
}

/// The `daticert.xml` fixtures, of every kind, error code, recipient kind and receipt format.
const FIXTURES: [&str; 11] = [
    "acceptance.xml",
    "delivery-error.xml",
    "delivery-full.xml",
    "delivery-short.xml",
    "delivery-summary.xml",
    "non-acceptance-virus.xml",
    "taken-in-charge.xml",
    "timeout-external.xml",
    "timeout-warning.xml",
    "transport.xml",
    "virus-detected.xml",
];

/// Reads a `daticert.xml` fixture.
fn daticert(name: &str) -> CertificationData {
    let xml = std::fs::read_to_string(format!(
        "{}/tests/fixtures/daticert/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("the fixture exists");
    CertificationData::from_xml(&xml).expect("the fixture reads")
}

/// One row of `receipts`.
type Row = (
    Kind,
    MessageKind,
    ErrorCode,
    RecipientKind,
    MessageId,
    Option<MessageId>,
    Option<ReceiptKind>,
    CertificationData,
);

/// The row `receipts` holds for `data`, carried in a message of `message_kind`.
fn row(data: CertificationData, message_kind: MessageKind) -> Row {
    (
        data.kind,
        message_kind,
        data.error,
        data.header.recipients[0].kind,
        data.data.identifier.clone(),
        data.data.message_id.clone(),
        data.data.receipt,
        data,
    )
}

/// Stores a row of `receipts` for every fixture, and one more holding an anomaly envelope's kind, loads every row back
/// equal, and counts the rows of one kind, error code, recipient kind and receipt format.
macro_rules! store_and_load {
    ($connection:expr) => {{
        let mut expected = Vec::new();
        for (id, name) in (1..).zip(FIXTURES) {
            let data = daticert(name);
            expected.push(row(data.clone(), MessageKind::Certified(data.kind)));
            expected.push(row(data, MessageKind::Anomaly));
            for (offset, (kind, message_kind, error, recipient_kind, identifier, message_id, receipt, data)) in
                (0..).zip(&expected[expected.len() - 2..])
            {
                diesel::insert_into(receipts::table)
                    .values((
                        receipts::id.eq(id * 2 + offset),
                        receipts::kind.eq(kind),
                        receipts::message_kind.eq(message_kind),
                        receipts::error.eq(error),
                        receipts::recipient_kind.eq(recipient_kind),
                        receipts::identifier.eq(identifier),
                        receipts::message_id.eq(message_id.as_ref()),
                        receipts::receipt.eq(receipt),
                        receipts::data.eq(data),
                    ))
                    .execute($connection)
                    .expect("the row stores");
            }
        }
        let loaded: Vec<Row> = receipts::table
            .order(receipts::id)
            .select((
                receipts::kind,
                receipts::message_kind,
                receipts::error,
                receipts::recipient_kind,
                receipts::identifier,
                receipts::message_id,
                receipts::receipt,
                receipts::data,
            ))
            .load($connection)
            .expect("the rows load");
        assert_eq!(loaded, expected);
        let mut count = |query: receipts::BoxedQuery<'_, _>| -> i64 {
            query.count().get_result($connection).expect("the rows count")
        };
        assert_eq!(count(receipts::table.filter(receipts::kind.eq(Kind::Delivery)).into_boxed()), 6);
        assert_eq!(count(receipts::table.filter(receipts::message_kind.eq(MessageKind::Anomaly)).into_boxed()), 11);
        assert_eq!(count(receipts::table.filter(receipts::error.eq(ErrorCode::Virus)).into_boxed()), 4);
        assert_eq!(
            count(receipts::table.filter(receipts::recipient_kind.eq(RecipientKind::External)).into_boxed()),
            2
        );
        assert_eq!(count(receipts::table.filter(receipts::receipt.eq(ReceiptKind::Short)).into_boxed()), 2);
        // Every fixture certifies the same send, so the identifier matches every row and another matches none.
        for (identifier, rows) in [
            ("<opec001.20261108101500.00001.01.1.1@pec.example.it>", 22),
            ("opec001.20261108101500.00002.01.1.1@pec.example.it", 0),
        ] {
            let identifier: MessageId = identifier.parse().expect("the identifier reads");
            assert_eq!(count(receipts::table.filter(receipts::identifier.eq(&identifier)).into_boxed()), rows);
        }
    }};
}

/// The URL in the environment variable `variable`.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
fn database_url(variable: &str) -> String {
    std::env::var(variable)
        .unwrap_or_else(|error| panic!("{variable} names a scratch database: {error}"))
}

/// `CREATE TABLE receipts` with `$text` as the type of its text columns, `$prefix` before `TABLE`.
macro_rules! create_receipts {
    ($connection:expr, $prefix:literal, $text:literal) => {
        // Diesel has no DDL builder, so the table `receipts` describes is created as SQL.
        diesel::sql_query(concat!(
            "CREATE ",
            $prefix,
            "TABLE receipts (id INTEGER PRIMARY KEY, ",
            "kind ",
            $text,
            " NOT NULL, message_kind ",
            $text,
            " NOT NULL, error ",
            $text,
            " NOT NULL, ",
            "recipient_kind ",
            $text,
            " NOT NULL, identifier ",
            $text,
            " NOT NULL, message_id ",
            $text,
            ", ",
            "receipt ",
            $text,
            ", data ",
            $text,
            " NOT NULL)"
        ))
        .execute($connection)
        .expect("the table is created")
    };
}

#[cfg(feature = "diesel-sqlite")]
#[test]
fn sqlite_stores_every_mapping() {
    let connection = &mut SqliteConnection::establish(":memory:").expect("SQLite opens");
    create_receipts!(connection, "", "TEXT");
    store_and_load!(connection);
}

#[cfg(feature = "diesel-sqlite")]
#[test]
fn sqlite_text_outside_the_rules_fails_to_load() {
    let connection = &mut SqliteConnection::establish(":memory:").expect("SQLite opens");
    create_receipts!(connection, "", "TEXT");
    diesel::sql_query(
        "INSERT INTO receipts VALUES (1, 'consegna', 'anomalia', 'none', 'Certified', 'no-at-sign', \
         'no-at-sign', 'short', '<postacert')",
    )
    .execute(connection)
    .expect("the text stores");
    /// Loads the column `$column` of the row as a `$type`, expecting the value to be refused.
    macro_rules! refused {
        ($type:ty, $column:expr) => {
            let loaded = receipts::table.select($column).first::<$type>(connection);
            assert!(
                matches!(loaded, Err(diesel::result::Error::DeserializationError(_))),
                "{loaded:?}"
            );
        };
    }
    refused!(Kind, receipts::kind);
    refused!(MessageKind, receipts::message_kind);
    refused!(ErrorCode, receipts::error);
    refused!(RecipientKind, receipts::recipient_kind);
    refused!(MessageId, receipts::identifier);
    refused!(Option<MessageId>, receipts::message_id);
    refused!(Option<ReceiptKind>, receipts::receipt);
    refused!(CertificationData, receipts::data);
}

#[cfg(feature = "diesel-postgres")]
#[test]
fn postgres_stores_every_mapping() {
    let connection = &mut PgConnection::establish(&database_url("POSTACERT_POSTGRES_URL"))
        .expect("PostgreSQL connects");
    connection
        .begin_test_transaction()
        .expect("the test transaction opens");
    create_receipts!(connection, "TEMPORARY ", "TEXT");
    store_and_load!(connection);
    // Diesel has no DDL builder, so the table `xml_receipts` describes is created as SQL.
    diesel::sql_query(
        "CREATE TEMPORARY TABLE xml_receipts (id INTEGER PRIMARY KEY, data XML NOT NULL)",
    )
    .execute(connection)
    .expect("the table is created");
    let expected: Vec<CertificationData> = FIXTURES.into_iter().map(daticert).collect();
    for (id, data) in (1..).zip(&expected) {
        diesel::insert_into(xml_receipts::table)
            .values((xml_receipts::id.eq(id), xml_receipts::data.eq(data)))
            .execute(connection)
            .expect("the row stores");
    }
    let loaded: Vec<CertificationData> = xml_receipts::table
        .order(xml_receipts::id)
        .select(xml_receipts::data)
        .load(connection)
        .expect("the rows load");
    assert_eq!(loaded, expected);
}

#[cfg(feature = "diesel-mysql")]
#[test]
fn mysql_stores_every_mapping() {
    let connection = &mut MysqlConnection::establish(&database_url("POSTACERT_MYSQL_URL"))
        .expect("MySQL connects");
    create_receipts!(connection, "TEMPORARY ", "LONGTEXT CHARACTER SET utf8mb4");
    store_and_load!(connection);
}

#[cfg(feature = "diesel-mariadb")]
#[test]
fn mariadb_stores_every_mapping() {
    let connection = &mut MariadbConnection::establish(&database_url("POSTACERT_MARIADB_URL"))
        .expect("MariaDB connects");
    create_receipts!(connection, "TEMPORARY ", "LONGTEXT CHARACTER SET utf8mb4");
    store_and_load!(connection);
}
