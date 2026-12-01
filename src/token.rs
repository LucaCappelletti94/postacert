//! Values written as one token: the names the rules give kinds, error codes, recipient kinds and receipt formats, and
//! message identifiers. `daticert.xml`, the `serde` feature and the `diesel` columns all write the same token.

use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serializer};

use crate::Error;

/// A value written as one token and read back by [`FromStr`].
pub(crate) trait Token: FromStr<Err = Error> {
    /// The token the value is written as.
    fn token(&self) -> &str;
}

/// Implements [`Token`] and [`FromStr`] for a fieldless enum from the token of each variant, refusing any other text
/// with the error `$refused` builds from it.
macro_rules! tokens {
    ($type:ty, |$text:ident| $refused:expr, { $($variant:ident => $token:literal,)+ }) => {
        impl $crate::token::Token for $type {
            fn token(&self) -> &str {
                match self {
                    $(Self::$variant => $token,)+
                }
            }
        }

        impl core::str::FromStr for $type {
            type Err = $crate::Error;

            fn from_str($text: &str) -> Result<Self, $crate::Error> {
                match $text {
                    $($token => Ok(Self::$variant),)+
                    _ => Err($refused),
                }
            }
        }

        $crate::token::by_token!($type);
    };
}

/// Implements the `serde` traits and the `diesel` text column mapping of a [`Token`] type through its token, each when
/// its feature is enabled.
macro_rules! by_token {
    ($type:ty) => {
        #[cfg(feature = "serde")]
        impl serde::Serialize for $type {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                $crate::token::serialize(self, serializer)
            }
        }

        #[cfg(feature = "serde")]
        impl<'de> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                $crate::token::deserialize(deserializer)
            }
        }

        #[cfg(feature = "diesel")]
        $crate::diesel::impl_token!($type);
    };
}

pub(crate) use {by_token, tokens};

/// Writes `value` as its token.
pub(crate) fn serialize<T: Token, S: Serializer>(
    value: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.token())
}

/// Reads a value from its text with [`FromStr`].
pub(crate) fn deserialize<'de, T: FromStr<Err = Error>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    deserializer.deserialize_str(Parse(PhantomData))
}

/// Reads an optional value from its text with [`FromStr`].
pub(crate) fn deserialize_option<'de, T: FromStr<Err = Error>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Ok(Option::<Parsed<T>>::deserialize(deserializer)?.map(|parsed| parsed.0))
}

/// A value read from its text with [`FromStr`].
struct Parsed<T>(T);

impl<'de, T: FromStr<Err = Error>> Deserialize<'de> for Parsed<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize(deserializer).map(Self)
    }
}

/// The visitor reading a string with [`FromStr`], borrowed or not.
struct Parse<T>(PhantomData<T>);

impl<T: FromStr<Err = Error>> Visitor<'_> for Parse<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a string")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<T, E> {
        text.parse().map_err(E::custom)
    }
}
