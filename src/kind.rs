//! The kinds of message a PEC provider generates.

use core::str::FromStr;

use crate::Error;
use crate::token::{Token, by_token, tokens};

/// The kind of a certified message, the `tipo` of `daticert.xml` (§7.4), written as that token.
///
/// Every kind but [`Kind::Transport`] is a receipt or notice named by `X-Ricevuta`. The transport envelope is named
/// by `X-Trasporto: posta-certificata`. Reading a token the rules do not define fails with [`Error::UnknownKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "diesel",
    derive(diesel::expression::AsExpression, diesel::deserialize::FromSqlRow),
    diesel(sql_type = diesel::sql_types::Text)
)]
pub enum Kind {
    /// `accettazione`: the sender's provider accepted the message (§6.3.3).
    Acceptance,
    /// `non-accettazione`: the sender's provider refused the message, for a formal error or a virus (§6.3.2,
    /// §6.4.3.1).
    NonAcceptance,
    /// `presa-in-carico`: the recipient's provider took the message over from the sender's (§6.4.1).
    TakenInCharge,
    /// `avvenuta-consegna`: the message reached the recipient's mailbox (§6.5.2).
    Delivery,
    /// `posta-certificata`: the transport envelope carrying the original message (§6.3.4).
    Transport,
    /// `errore-consegna`: the message could not be delivered, for an error or a virus (§6.5.3, §6.4.3.3).
    DeliveryError,
    /// `preavviso-errore-consegna`: no delivery receipt arrived within 12 or 24 hours (§6.3.5).
    DeliveryTimeoutWarning,
    /// `rilevazione-virus`: the recipient's provider found a virus, sent to the sender's provider (§6.4.3.2).
    VirusDetected,
}

tokens!(Kind, |text| Error::UnknownKind(text.to_owned()), {
    Acceptance => "accettazione",
    NonAcceptance => "non-accettazione",
    TakenInCharge => "presa-in-carico",
    Delivery => "avvenuta-consegna",
    Transport => "posta-certificata",
    DeliveryError => "errore-consegna",
    DeliveryTimeoutWarning => "preavviso-errore-consegna",
    VirusDetected => "rilevazione-virus",
});

/// What a message is, read from `X-Ricevuta` or `X-Trasporto`.
///
/// It is written as the token of its [`Kind`], or as `errore` for [`MessageKind::Anomaly`], the value of `X-Trasporto`
/// on an anomaly envelope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "diesel",
    derive(diesel::expression::AsExpression, diesel::deserialize::FromSqlRow),
    diesel(sql_type = diesel::sql_types::Text)
)]
pub enum MessageKind {
    /// A receipt, a notice or a transport envelope, each carrying certification data.
    Certified(Kind),
    /// `X-Trasporto: errore`: a message that arrived without being valid PEC, wrapped by the recipient's provider
    /// with no certification data (§6.4.2).
    Anomaly,
}

impl Token for MessageKind {
    fn token(&self) -> &str {
        match self {
            Self::Certified(kind) => kind.token(),
            Self::Anomaly => "errore",
        }
    }
}

impl FromStr for MessageKind {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        if text == "errore" {
            Ok(Self::Anomaly)
        } else {
            text.parse().map(Self::Certified)
        }
    }
}

by_token!(MessageKind);
