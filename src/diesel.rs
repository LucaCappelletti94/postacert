//! Column mappings for `diesel`.
//!
//! [`Kind`](crate::Kind), [`MessageKind`](crate::MessageKind), [`ErrorCode`](crate::ErrorCode),
//! [`RecipientKind`](crate::RecipientKind), [`ReceiptKind`](crate::ReceiptKind) and [`MessageId`](crate::MessageId)
//! store in a text column as the token their `serde` form writes. [`CertificationData`] stores in a text column, and in
//! an [`Xml`] column on `PostgreSQL`, as the `daticert.xml` [`CertificationData::to_xml`] writes. The signature of a
//! received message covers its bytes, which belong in a binary column of their own.

#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::backend::Backend;
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-sqlite",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::deserialize;
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::query_builder::bind_collector::RawBytesBindCollector;
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use ::diesel::serialize::{self, IsNull, Output};

#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-sqlite",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
use crate::{CertificationData, Error};

/// The `PostgreSQL` `xml` type.
#[cfg(feature = "diesel-postgres")]
#[derive(
    Debug, Clone, Copy, Default, ::diesel::sql_types::SqlType, ::diesel::query_builder::QueryId,
)]
#[diesel(postgres_type(oid = 142, array_oid = 143))]
pub struct Xml;

/// Reads a value from the UTF-8 text of a column with `parse`.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-sqlite",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
pub(crate) fn read<T>(
    bytes: &[u8],
    parse: impl FnOnce(&str) -> Result<T, Error>,
) -> deserialize::Result<T> {
    Ok(parse(core::str::from_utf8(bytes)?)?)
}

/// Writes `data` as `daticert.xml` into the bind buffer of a backend whose binds are raw bytes.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
fn write<DB>(data: &CertificationData, out: &mut Output<'_, '_, DB>) -> serialize::Result
where
    for<'c> DB: Backend<BindCollector<'c> = RawBytesBindCollector<DB>>,
{
    data.write_xml(&mut Utf8Writer(out))?;
    Ok(IsNull::No)
}

/// Writes text into a byte sink as UTF-8.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
struct Utf8Writer<W>(W);

#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
impl<W: std::io::Write> core::fmt::Write for Utf8Writer<W> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        self.0
            .write_all(text.as_bytes())
            .map_err(|_| core::fmt::Error)
    }
}

/// Implements the text column mapping of a [`Token`](crate::token::Token) type on every backend whose feature is
/// enabled.
macro_rules! impl_token {
    ($type:ty) => {
        impl<DB: ::diesel::backend::Backend>
            ::diesel::serialize::ToSql<::diesel::sql_types::Text, DB> for $type
        where
            str: ::diesel::serialize::ToSql<::diesel::sql_types::Text, DB>,
        {
            fn to_sql<'b>(
                &'b self,
                out: &mut ::diesel::serialize::Output<'b, '_, DB>,
            ) -> ::diesel::serialize::Result {
                <str as ::diesel::serialize::ToSql<::diesel::sql_types::Text, DB>>::to_sql(
                    $crate::token::Token::token(self),
                    out,
                )
            }
        }
        #[cfg(feature = "diesel-postgres")]
        $crate::diesel::impl_token!(@raw_bytes $type, ::diesel::pg::Pg);
        #[cfg(feature = "diesel-mysql")]
        $crate::diesel::impl_token!(@raw_bytes $type, ::diesel::mysql::Mysql);
        #[cfg(feature = "diesel-mariadb")]
        $crate::diesel::impl_token!(@raw_bytes $type, ::diesel::mariadb::Mariadb);
        #[cfg(feature = "diesel-sqlite")]
        impl ::diesel::deserialize::FromSql<::diesel::sql_types::Text, ::diesel::sqlite::Sqlite>
            for $type
        {
            fn from_sql(
                mut value: ::diesel::sqlite::SqliteValue<'_, '_, '_>,
            ) -> ::diesel::deserialize::Result<Self> {
                // `read_text` would replace bytes that are not UTF-8, which `read` refuses instead.
                $crate::diesel::read(value.read_blob(), str::parse)
            }
        }
    };
    (@raw_bytes $type:ty, $backend:ty) => {
        impl ::diesel::deserialize::FromSql<::diesel::sql_types::Text, $backend> for $type {
            fn from_sql(
                value: <$backend as ::diesel::backend::Backend>::RawValue<'_>,
            ) -> ::diesel::deserialize::Result<Self> {
                $crate::diesel::read(value.as_bytes(), str::parse)
            }
        }
    };
}

pub(crate) use impl_token;

/// Implements the column mappings of [`CertificationData`] on a backend whose binds are raw bytes, for the SQL type
/// `$sql_type`.
#[cfg(any(
    feature = "diesel-postgres",
    feature = "diesel-mysql",
    feature = "diesel-mariadb"
))]
macro_rules! impl_certification_data {
    ($sql_type:ty, $backend:ty) => {
        impl ::diesel::serialize::ToSql<$sql_type, $backend> for CertificationData {
            fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, $backend>) -> serialize::Result {
                write(self, out)
            }
        }

        impl ::diesel::deserialize::FromSql<$sql_type, $backend> for CertificationData {
            fn from_sql(value: <$backend as Backend>::RawValue<'_>) -> deserialize::Result<Self> {
                read(value.as_bytes(), CertificationData::from_xml)
            }
        }
    };
}

#[cfg(feature = "diesel-postgres")]
impl_certification_data!(::diesel::sql_types::Text, ::diesel::pg::Pg);
#[cfg(feature = "diesel-postgres")]
impl_certification_data!(Xml, ::diesel::pg::Pg);
#[cfg(feature = "diesel-mysql")]
impl_certification_data!(::diesel::sql_types::Text, ::diesel::mysql::Mysql);
#[cfg(feature = "diesel-mariadb")]
impl_certification_data!(::diesel::sql_types::Text, ::diesel::mariadb::Mariadb);

#[cfg(feature = "diesel-sqlite")]
impl ::diesel::serialize::ToSql<::diesel::sql_types::Text, ::diesel::sqlite::Sqlite>
    for CertificationData
{
    fn to_sql<'b>(
        &'b self,
        out: &mut ::diesel::serialize::Output<'b, '_, ::diesel::sqlite::Sqlite>,
    ) -> ::diesel::serialize::Result {
        // `SQLite` binds text it owns or borrows for the whole statement, so the document is written out first.
        out.set_value(self.to_xml()?);
        Ok(::diesel::serialize::IsNull::No)
    }
}

#[cfg(feature = "diesel-sqlite")]
impl ::diesel::deserialize::FromSql<::diesel::sql_types::Text, ::diesel::sqlite::Sqlite>
    for CertificationData
{
    fn from_sql(
        mut value: ::diesel::sqlite::SqliteValue<'_, '_, '_>,
    ) -> ::diesel::deserialize::Result<Self> {
        read(value.read_blob(), Self::from_xml)
    }
}
