//! The certification data a provider attaches as `daticert.xml`, per the DTD of §7.4.

use core::fmt;
use core::str::FromStr;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::Offset;

use crate::token::tokens;
use crate::{Error, Kind, MessageId};

/// The content of a `daticert.xml` attachment, the root element `postacert`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "diesel",
    derive(diesel::expression::AsExpression, diesel::deserialize::FromSqlRow),
    diesel(sql_type = diesel::sql_types::Text)
)]
#[cfg_attr(feature = "diesel-postgres", diesel(sql_type = crate::diesel::Xml))]
pub struct CertificationData {
    /// The kind of message the data certifies, the `tipo` attribute.
    pub kind: Kind,
    /// The error the message reports, the `errore` attribute, `nessuno` when absent.
    pub error: ErrorCode,
    /// The header data of the original message, `intestazione`.
    pub header: Header,
    /// The provider's data on the message, `dati`.
    pub data: Data,
}

/// The `errore` attribute of `postacert`, written as its token.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "diesel",
    derive(diesel::expression::AsExpression, diesel::deserialize::FromSqlRow),
    diesel(sql_type = diesel::sql_types::Text)
)]
pub enum ErrorCode {
    /// `nessuno`: no error.
    #[default]
    None,
    /// `no-dest`: the recipient does not exist, on a delivery error.
    NoRecipient,
    /// `no-dominio`: the recipient's domain does not exist, on a delivery error.
    NoDomain,
    /// `virus`: a virus, on a delivery error or a non-acceptance.
    Virus,
    /// `altro`: any other error.
    Other,
}

tokens!(ErrorCode, |text| Error::InvalidValue { name: "errore", value: text.to_owned() }, {
    None => "nessuno",
    NoRecipient => "no-dest",
    NoDomain => "no-dominio",
    Virus => "virus",
    Other => "altro",
});

/// The header data of the original message, `intestazione`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Header {
    /// The `From` of the original message, `mittente`.
    pub sender: String,
    /// Every `To` and `Cc` recipient of the original message, `destinatari`, at least one.
    pub recipients: Vec<Recipient>,
    /// The `Reply-To` of the original message, `risposte`.
    pub reply_to: String,
    /// The `Subject` of the original message, `oggetto`.
    pub subject: Option<String>,
}

/// One recipient of the original message, a `destinatari` element.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Recipient {
    /// Whether the recipient is a PEC mailbox, the `tipo` attribute.
    pub kind: RecipientKind,
    /// The recipient's address, which the certification DTD permits to be empty.
    pub address: String,
}

/// The `tipo` attribute of `destinatari`, written as its token.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "diesel",
    derive(diesel::expression::AsExpression, diesel::deserialize::FromSqlRow),
    diesel(sql_type = diesel::sql_types::Text)
)]
pub enum RecipientKind {
    /// `certificato`: a PEC mailbox.
    #[default]
    Certified,
    /// `esterno`: an ordinary mailbox outside PEC.
    External,
}

tokens!(RecipientKind, |text| Error::InvalidValue { name: "destinatari tipo", value: text.to_owned() }, {
    Certified => "certificato",
    External => "esterno",
});

/// The provider's data on the message, `dati`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Data {
    /// The provider certifying the data, `gestore-emittente`.
    pub provider: String,
    /// When the provider processed the message, `data`.
    pub at: CertifiedAt,
    /// The identifier the sender's provider gave the message, `identificativo`.
    pub identifier: MessageId,
    /// The `Message-ID` the message carried before the provider replaced it, `msgid`.
    pub message_id: Option<MessageId>,
    /// The delivery receipt format the sender asked for, `ricevuta`, on transport envelopes and delivery receipts.
    pub receipt: Option<ReceiptKind>,
    /// The recipient the delivery was made or tried for, `consegna`.
    pub delivered_to: Option<String>,
    /// The recipients a taken-in-charge receipt covers, `ricezione`.
    pub received_for: Vec<String>,
    /// The short description of the error, `errore-esteso`.
    pub extended_error: Option<String>,
}

/// The `tipo` attribute of `ricevuta`, the delivery receipt format (§6.5.2), written as the token `daticert.xml` and
/// `X-TipoRicevuta` carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "diesel",
    derive(diesel::expression::AsExpression, diesel::deserialize::FromSqlRow),
    diesel(sql_type = diesel::sql_types::Text)
)]
pub enum ReceiptKind {
    /// `completa`: the receipt carries the original message.
    Full,
    /// `breve`: the receipt carries the original message with its attachments replaced by their hashes.
    Short,
    /// `sintetica`: the receipt carries only the certification data.
    Summary,
}

tokens!(ReceiptKind, |text| Error::InvalidValue { name: "ricevuta tipo", value: text.to_owned() }, {
    Full => "completa",
    Short => "breve",
    Summary => "sintetica",
});

/// The local date, time and UTC offset a provider certifies, the `data` element (§7.2, §7.4).
///
/// It reads and writes as RFC 3339 with its offset and whole seconds, `2026-11-08T10:15:00+01:00`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CertifiedAt {
    /// The local date, `giorno`.
    date: Date,
    /// The local time, `ora`.
    time: Time,
    /// The difference between local time and UTC, the `zona` attribute.
    offset: Offset,
    /// The instant the three fields denote.
    timestamp: Timestamp,
}

impl CertifiedAt {
    /// The instant at `time` on `date`, local to `offset`.
    ///
    /// # Errors
    ///
    /// Fails when the year is negative, the time has fractional seconds, the offset has fractional minutes, or the instant exceeds [`Timestamp`]'s range.
    pub fn new(date: Date, time: Time, offset: Offset) -> Result<Self, jiff::Error> {
        if date.year() < 0 {
            return Err(jiff::Error::from_args(format_args!(
                "{date} has a negative year"
            )));
        }
        if time.subsec_nanosecond() != 0 {
            return Err(jiff::Error::from_args(format_args!(
                "{time} has a sub-second part"
            )));
        }
        if offset.seconds() % 60 != 0 {
            return Err(jiff::Error::from_args(format_args!(
                "{offset} has a sub-minute part"
            )));
        }
        let timestamp = offset.to_timestamp(date.to_datetime(time))?;
        Ok(Self {
            date,
            time,
            offset,
            timestamp,
        })
    }

    /// The local date.
    #[must_use]
    pub const fn date(&self) -> Date {
        self.date
    }

    /// The local time.
    #[must_use]
    pub const fn time(&self) -> Time {
        self.time
    }

    /// The difference between local time and UTC.
    #[must_use]
    pub const fn offset(&self) -> Offset {
        self.offset
    }

    /// The instant the provider certifies.
    #[must_use]
    pub const fn timestamp(&self) -> Timestamp {
        self.timestamp
    }

    /// The offset's sign and its hours and minutes.
    const fn zone(&self) -> (char, i32, i32) {
        let seconds = self.offset.seconds();
        let minutes = seconds.abs() / 60;
        (
            if seconds < 0 { '-' } else { '+' },
            minutes / 60,
            minutes % 60,
        )
    }
}

impl fmt::Display for CertifiedAt {
    /// Writes RFC 3339 with the offset, `2026-11-08T10:15:00+01:00`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (sign, hours, minutes) = self.zone();
        write!(
            formatter,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{hours:02}:{minutes:02}",
            self.date.year(),
            self.date.month(),
            self.date.day(),
            self.time.hour(),
            self.time.minute(),
            self.time.second(),
        )
    }
}

impl FromStr for CertifiedAt {
    type Err = Error;

    /// Reads RFC 3339 with whole seconds and a `+hh:mm` or `-hh:mm` offset, the form [`Display`](fmt::Display) writes.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] for any other form, a date or time that does not exist, or a negative year.
    fn from_str(text: &str) -> Result<Self, Error> {
        let parsed = match *text.as_bytes() {
            [
                y1,
                y2,
                y3,
                y4,
                b'-',
                m1,
                m2,
                b'-',
                d1,
                d2,
                b'T',
                h1,
                h2,
                b':',
                n1,
                n2,
                b':',
                s1,
                s2,
                sign,
                zh1,
                zh2,
                b':',
                zm1,
                zm2,
            ] => certified_at(
                [y1, y2, y3, y4, m1, m2, d1, d2],
                [h1, h2, n1, n2, s1, s2],
                [sign, zh1, zh2, zm1, zm2],
            ),
            _ => None,
        };
        parsed.ok_or_else(|| Error::InvalidValue {
            name: "certified time",
            value: text.to_owned(),
        })
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for CertifiedAt {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for CertifiedAt {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::token::deserialize(deserializer)
    }
}

/// The certified time from the digits of `yyyymmdd`, of `hhmmss`, and the sign and digits of the zone `[+|-]hhmm`,
/// `None` when any departs from §7.2.
fn certified_at(date: [u8; 8], time: [u8; 6], zone: [u8; 5]) -> Option<CertifiedAt> {
    let [y1, y2, y3, y4, m1, m2, d1, d2] = date;
    let [h1, h2, n1, n2, s1, s2] = time;
    let [sign @ (b'+' | b'-'), zh1, zh2, zm1, zm2] = zone else {
        return None;
    };
    let year = i16::try_from(digits(&[y1, y2, y3, y4])?).ok()?;
    let date = Date::new(year, digits2(m1, m2)?, digits2(d1, d2)?).ok()?;
    let time = Time::new(digits2(h1, h2)?, digits2(n1, n2)?, digits2(s1, s2)?, 0).ok()?;
    let (zone_hours, zone_minutes) = (i32::from(digits2(zh1, zh2)?), i32::from(digits2(zm1, zm2)?));
    if zone_minutes >= 60 {
        return None;
    }
    let seconds = (zone_hours * 60 + zone_minutes) * 60;
    let offset = Offset::from_seconds(if sign == b'-' { -seconds } else { seconds }).ok()?;
    CertifiedAt::new(date, time, offset).ok()
}

/// The value of ASCII decimal digits, `None` when any byte is not one.
fn digits(bytes: &[u8]) -> Option<u32> {
    bytes.iter().try_fold(0_u32, |value, byte| {
        byte.is_ascii_digit()
            .then(|| value * 10 + u32::from(byte - b'0'))
    })
}

/// The value of two ASCII decimal digits.
fn digits2(tens: u8, units: u8) -> Option<i8> {
    i8::try_from(digits(&[tens, units])?).ok()
}

impl CertificationData {
    /// Reads a `daticert.xml`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::CertificationData`] when the document does not follow the DTD of §7.4: an unknown `tipo`,
    /// a missing element, no `destinatari`, or a date, time or zone outside the format of §7.2.
    pub fn from_xml(xml: &str) -> Result<Self, Error> {
        xml::Postacert::deserialize(&mut quick_xml::de::Deserializer::from_str(xml))
            .map_err(|error| Error::CertificationData(error.to_string()))
    }

    /// Writes the data as a `daticert.xml` in UTF-8, with its XML declaration.
    ///
    /// # Errors
    ///
    /// Returns [`Error::CertificationData`] when there are no recipients or serialization fails.
    pub fn to_xml(&self) -> Result<String, Error> {
        let mut xml = String::new();
        self.write_xml(&mut xml)?;
        Ok(xml)
    }

    /// Writes the data as a `daticert.xml` into `out`, with its XML declaration.
    pub(crate) fn write_xml(&self, out: &mut impl fmt::Write) -> Result<(), Error> {
        if self.header.recipients.is_empty() {
            return Err(Error::CertificationData(
                "at least one recipient is required".to_owned(),
            ));
        }
        self.write_document(out)
            .map_err(|error| Error::CertificationData(error.to_string()))
    }

    /// Writes the XML declaration and the `postacert` element into `out`.
    fn write_document(&self, out: &mut impl fmt::Write) -> Result<(), quick_xml::SeError> {
        out.write_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")?;
        let mut serializer = quick_xml::se::Serializer::new(&mut *out);
        serializer.indent(' ', 2);
        xml::Postacert::serialize(self, serializer)?;
        Ok(out.write_char('\n')?)
    }
}

/// The `daticert.xml` form of the certification data, with the element and attribute names of the DTD of §7.4.
mod xml {
    use jiff::civil::{Date, Time};
    use serde::{Deserialize, Serialize};

    use super::{
        CertificationData, CertifiedAt, Data, ErrorCode, Header, ReceiptKind, Recipient,
        RecipientKind,
    };
    use crate::{Kind, MessageId};

    /// The root element `postacert`.
    #[derive(Serialize, Deserialize)]
    #[serde(remote = "CertificationData", rename = "postacert")]
    pub(super) struct Postacert {
        /// The `tipo` attribute.
        #[serde(rename = "@tipo", with = "crate::token")]
        kind: Kind,
        /// The `errore` attribute.
        #[serde(rename = "@errore", default, with = "crate::token")]
        error: ErrorCode,
        /// The `intestazione` element.
        #[serde(rename = "intestazione", with = "Intestazione")]
        header: Header,
        /// The `dati` element.
        #[serde(rename = "dati", with = "Dati")]
        data: Data,
    }

    /// The `intestazione` element.
    #[derive(Serialize, Deserialize)]
    #[serde(remote = "Header")]
    struct Intestazione {
        /// The `mittente` element.
        #[serde(rename = "mittente")]
        sender: String,
        /// The `destinatari` elements.
        #[serde(rename = "destinatari", with = "destinatari")]
        recipients: Vec<Recipient>,
        /// The `risposte` element.
        #[serde(rename = "risposte")]
        reply_to: String,
        /// The `oggetto` element.
        #[serde(rename = "oggetto", default, skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
    }

    /// One `destinatari` element.
    #[derive(Serialize, Deserialize)]
    #[serde(remote = "Recipient")]
    struct Destinatari {
        /// The `tipo` attribute.
        #[serde(rename = "@tipo", default, with = "crate::token")]
        kind: RecipientKind,
        /// The address, the element's text.
        #[serde(rename = "$text", default)]
        address: String,
    }

    /// The `destinatari` elements of `intestazione`.
    mod destinatari {
        use serde::{Deserialize, Deserializer, Serialize, Serializer};

        use super::{Destinatari, Recipient};

        /// A recipient to write.
        struct Written<'a>(&'a Recipient);

        impl Serialize for Written<'_> {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                Destinatari::serialize(self.0, serializer)
            }
        }

        /// A recipient read.
        struct Read(Recipient);

        impl<'de> Deserialize<'de> for Read {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Destinatari::deserialize(deserializer).map(Self)
            }
        }

        /// Writes every recipient as a `destinatari` element.
        pub(super) fn serialize<S: Serializer>(
            recipients: &[Recipient],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            serializer.collect_seq(recipients.iter().map(Written))
        }

        /// Reads every `destinatari` element.
        pub(super) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Vec<Recipient>, D::Error> {
            Ok(Vec::<Read>::deserialize(deserializer)?
                .into_iter()
                .map(|read| read.0)
                .collect())
        }
    }

    /// The `dati` element.
    #[derive(Serialize, Deserialize)]
    #[serde(remote = "Data")]
    struct Dati {
        /// The `gestore-emittente` element.
        #[serde(rename = "gestore-emittente")]
        provider: String,
        /// The `data` element.
        #[serde(rename = "data", with = "data")]
        at: CertifiedAt,
        /// The `identificativo` element.
        #[serde(rename = "identificativo", with = "crate::token")]
        identifier: MessageId,
        /// The `msgid` element.
        #[serde(
            rename = "msgid",
            default,
            skip_serializing_if = "Option::is_none",
            serialize_with = "crate::message_id::serialize_bracketed",
            deserialize_with = "crate::token::deserialize_option"
        )]
        message_id: Option<MessageId>,
        /// The `ricevuta` element.
        #[serde(
            rename = "ricevuta",
            default,
            skip_serializing_if = "Option::is_none",
            with = "ricevuta"
        )]
        receipt: Option<ReceiptKind>,
        /// The `consegna` element.
        #[serde(rename = "consegna", default, skip_serializing_if = "Option::is_none")]
        delivered_to: Option<String>,
        /// The `ricezione` elements.
        #[serde(rename = "ricezione", default, skip_serializing_if = "Vec::is_empty")]
        received_for: Vec<String>,
        /// The `errore-esteso` element.
        #[serde(
            rename = "errore-esteso",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        extended_error: Option<String>,
    }

    /// The `ricevuta` element, which carries the receipt format as its only attribute.
    mod ricevuta {
        use serde::{Deserialize, Deserializer, Serialize, Serializer};

        use super::ReceiptKind;

        /// The empty `ricevuta` element.
        #[derive(Serialize, Deserialize)]
        struct Element {
            /// The `tipo` attribute.
            #[serde(rename = "@tipo", with = "crate::token")]
            kind: ReceiptKind,
        }

        /// Writes the format as a `ricevuta` element.
        #[expect(
            clippy::ref_option,
            clippy::trivially_copy_pass_by_ref,
            reason = "serde's `with` passes the field by reference"
        )]
        pub(super) fn serialize<S: Serializer>(
            kind: &Option<ReceiptKind>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            kind.map(|kind| Element { kind }).serialize(serializer)
        }

        /// Reads the format from a `ricevuta` element.
        pub(super) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<ReceiptKind>, D::Error> {
            Ok(Option::<Element>::deserialize(deserializer)?.map(|element| element.kind))
        }
    }

    /// The `data` element: `zona`, `giorno` and `ora`.
    mod data {
        use serde::{Deserialize, Deserializer, Serialize, Serializer};

        use super::{CertifiedAt, Date, Time};
        use crate::certification::certified_at;

        /// The `data` element as written.
        #[derive(Serialize, Deserialize)]
        struct Element {
            /// `[+|-]hhmm`.
            #[serde(rename = "@zona")]
            zone: String,
            /// `gg/mm/aaaa`.
            giorno: String,
            /// `hh:mm:ss`.
            ora: String,
        }

        /// Writes the certified time as a `data` element.
        pub(super) fn serialize<S: Serializer>(
            at: &CertifiedAt,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            let (sign, hours, minutes) = at.zone();
            let (date, time): (Date, Time) = (at.date(), at.time());
            Element {
                zone: format!("{sign}{hours:02}{minutes:02}"),
                giorno: format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year()),
                ora: format!(
                    "{:02}:{:02}:{:02}",
                    time.hour(),
                    time.minute(),
                    time.second()
                ),
            }
            .serialize(serializer)
        }

        /// Reads the certified time from a `data` element.
        pub(super) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<CertifiedAt, D::Error> {
            let element = Element::deserialize(deserializer)?;
            read(&element).ok_or_else(|| {
                serde::de::Error::custom(format!(
                    "the date {:?} {:?} ({:?}) is not gg/mm/aaaa hh:mm:ss [+|-]hhmm",
                    element.giorno, element.ora, element.zone
                ))
            })
        }

        /// The certified time a `data` element gives, `None` when any field departs from §7.2.
        fn read(element: &Element) -> Option<CertifiedAt> {
            let [d1, d2, b'/', m1, m2, b'/', y1, y2, y3, y4] = *element.giorno.as_bytes() else {
                return None;
            };
            let [h1, h2, b':', n1, n2, b':', s1, s2] = *element.ora.as_bytes() else {
                return None;
            };
            let [sign, zh1, zh2, zm1, zm2] = *element.zone.as_bytes() else {
                return None;
            };
            certified_at(
                [y1, y2, y3, y4, m1, m2, d1, d2],
                [h1, h2, n1, n2, s1, s2],
                [sign, zh1, zh2, zm1, zm2],
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use core::fmt;

    use super::CertificationData;
    use crate::Error;

    /// A sink refusing every write, as a database bind buffer does when it cannot grow.
    struct Refusing;

    impl fmt::Write for Refusing {
        fn write_str(&mut self, _: &str) -> fmt::Result {
            Err(fmt::Error)
        }
    }

    #[test]
    fn refused_write_is_a_certification_data_error() {
        let data =
            CertificationData::from_xml(include_str!("../tests/fixtures/daticert/acceptance.xml"));
        let written = data.map(|data| data.write_xml(&mut Refusing));
        assert_eq!(
            written,
            Ok(Err(Error::CertificationData(
                "formatting error: an error occurred when formatting an argument".to_owned()
            )))
        );
    }
}
