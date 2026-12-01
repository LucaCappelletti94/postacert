//! The `serde` feature: every public data type writes the form these tests pin, reads it back equal, and refuses what
//! its constructor refuses.
#![cfg(feature = "serde")]
#![expect(
    clippy::expect_used,
    reason = "test code: the expect message names the failing step"
)]

use core::fmt::Debug;

use postacert::{
    AttachmentCheck, AttachmentHash, CertificationData, CertifiedAt, ErrorCode, Kind, Limits,
    Mailbox, MessageId, MessageKind, ReceiptKind, RecipientKind, Status, TextLineEnds,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Reads a `daticert.xml` fixture.
fn daticert(name: &str) -> CertificationData {
    let xml = std::fs::read_to_string(format!(
        "{}/tests/fixtures/daticert/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("the fixture exists");
    CertificationData::from_xml(&xml).expect("the fixture reads")
}

/// Checks `value` writes `expected` and reads back from it equal.
fn writes<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T, expected: &Value) {
    assert_eq!(
        &serde_json::to_value(value).expect("the value writes"),
        expected
    );
    assert_eq!(
        &serde_json::from_value::<T>(expected.clone()).expect("the value reads"),
        value
    );
}

/// The message `serde_json` gives for refusing `json` as a `T`.
fn refusal<T: DeserializeOwned + Debug>(json: &Value) -> String {
    serde_json::from_value::<T>(json.clone())
        .expect_err("the value is refused")
        .to_string()
}

#[test]
fn certification_data_writes_field_names() {
    writes(
        &daticert("delivery-short.xml"),
        &json!({
            "kind": "avvenuta-consegna",
            "error": "nessuno",
            "header": {
                "sender": "mario.rossi@pec.example.it",
                "recipients": [
                    {"kind": "certificato", "address": "ufficio.fatture@pec.example.it"}
                ],
                "reply_to": "mario.rossi@pec.example.it",
                "subject": "Invio fattura 00012"
            },
            "data": {
                "provider": "Gestore PEC di Esempio S.p.A.",
                "at": "2026-11-08T10:15:00+01:00",
                "identifier": "opec001.20261108101500.00001.01.1.1@pec.example.it",
                "message_id": "20261108101458.0001@client.example.it",
                "receipt": "breve",
                "delivered_to": "ufficio.fatture@pec.example.it",
                "received_for": [],
                "extended_error": null
            }
        }),
    );
}

#[test]
fn every_fixture_reads_back_equal() {
    for name in [
        "acceptance.xml",
        "delivery-error.xml",
        "delivery-full.xml",
        "delivery-summary.xml",
        "non-acceptance-virus.xml",
        "taken-in-charge.xml",
        "timeout-warning.xml",
        "transport.xml",
        "virus-detected.xml",
    ] {
        let data = daticert(name);
        let json = serde_json::to_string(&data).expect("the data writes");
        assert_eq!(
            serde_json::from_str::<CertificationData>(&json).expect("the data reads"),
            data,
            "{name}"
        );
    }
}

#[test]
fn xml_keeps_the_dtd_names() {
    let xml = daticert("delivery-short.xml")
        .to_xml()
        .expect("the data writes");
    assert!(xml.contains(r#"<postacert tipo="avvenuta-consegna" errore="nessuno">"#));
    assert!(xml.contains(r#"<ricevuta tipo="breve"/>"#));
    assert!(xml.contains(r#"<data zona="+0100">"#));
}

#[test]
fn enums_write_the_tokens_of_the_rules() {
    writes(
        &Kind::DeliveryTimeoutWarning,
        &json!("preavviso-errore-consegna"),
    );
    writes(&ErrorCode::NoDomain, &json!("no-dominio"));
    writes(&RecipientKind::External, &json!("esterno"));
    writes(&ReceiptKind::Summary, &json!("sintetica"));
    writes(
        &MessageKind::Certified(Kind::Transport),
        &json!("posta-certificata"),
    );
    writes(&MessageKind::Anomaly, &json!("errore"));
}

#[test]
fn unknown_tokens_are_refused() {
    assert_eq!(
        refusal::<Kind>(&json!("consegna")),
        r#"unknown PEC message kind "consegna""#
    );
    assert_eq!(
        refusal::<Kind>(&json!(1)),
        "invalid type: integer `1`, expected a string"
    );
    assert_eq!(
        refusal::<MessageKind>(&json!("Anomaly")),
        r#"unknown PEC message kind "Anomaly""#
    );
    assert_eq!(
        refusal::<ErrorCode>(&json!("none")),
        r#""none" is not a valid errore"#
    );
    assert_eq!(
        refusal::<RecipientKind>(&json!("Certified")),
        r#""Certified" is not a valid destinatari tipo"#
    );
    assert_eq!(
        refusal::<ReceiptKind>(&json!("short")),
        r#""short" is not a valid ricevuta tipo"#
    );
}

#[test]
fn message_id_writes_without_brackets() {
    let id: MessageId = "<a.b@example.it>".parse().expect("the identifier reads");
    writes(&id, &json!("a.b@example.it"));
    assert_eq!(
        serde_json::from_value::<MessageId>(json!("<a.b@example.it>")).expect("brackets read"),
        id
    );
    assert_eq!(
        refusal::<MessageId>(&json!("no-at-sign")),
        r#"invalid message identifier "no-at-sign""#
    );
}

#[test]
fn certified_at_writes_rfc_3339_with_its_offset() {
    let at = daticert("acceptance.xml").data.at;
    writes(&at, &json!("2026-11-08T10:15:00+01:00"));
    let west: CertifiedAt = "0001-01-01T00:00:00-09:30"
        .parse()
        .expect("a negative offset reads");
    writes(&west, &json!("0001-01-01T00:00:00-09:30"));
    for refused in [
        "2026-11-08T10:15:00Z",
        "2026-11-08T10:15:00.5+01:00",
        "2026-11-08T10:15:00+0100",
        "2026-11-08 10:15:00+01:00",
        "2026-02-30T10:15:00+01:00",
        "2026-11-08T10:15:00+01:60",
        "2026-11-08T10:15+01:00",
        "2026-11-08T10:15:00 01:00",
    ] {
        assert_eq!(
            refusal::<CertifiedAt>(&json!(refused)),
            format!("{refused:?} is not a valid certified time"),
        );
    }
}

#[test]
fn mailbox_writes_name_and_address() {
    writes(
        &Mailbox::named("Mario Rossi", "mario.rossi@pec.example.it").expect("the mailbox is valid"),
        &json!({"name": "Mario Rossi", "address": "mario.rossi@pec.example.it"}),
    );
    writes(
        &Mailbox::new("mario.rossi@pec.example.it").expect("the mailbox is valid"),
        &json!({"name": null, "address": "mario.rossi@pec.example.it"}),
    );
    assert_eq!(
        refusal::<Mailbox>(&json!({"name": null, "address": "\"quoted\"@example.it"})),
        r#"the message would be refused at submission: "\"quoted\"@example.it" is not a dot-atom address"#,
    );
    assert_eq!(
        refusal::<Mailbox>(&json!({"name": "a\u{7}b", "address": "a@example.it"})),
        "the message would be refused at submission: the display name \"a\\u{7}b\" holds a control character",
    );
}

#[test]
fn status_writes_snake_case_variants() {
    writes(&Status::OutsidePec, &json!("outside_pec"));
    writes(
        &Status::Delivered("2026-11-08T09:15:00Z".parse().expect("an instant")),
        &json!({"delivered": "2026-11-08T09:15:00Z"}),
    );
    writes(
        &Status::Refused(ErrorCode::Virus),
        &json!({"refused": "virus"}),
    );
}

#[test]
fn attachment_hash_writes_hexadecimal_sha1() {
    let json = json!({"name": "fattura.xml", "sha1": "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3"});
    let hash: AttachmentHash = serde_json::from_value(json.clone()).expect("the hash reads");
    assert_eq!(hash.name(), "fattura.xml");
    assert_eq!(hash.sha1()[..2], [0xa9, 0x4a]);
    writes(&hash, &json);
    assert_eq!(
        serde_json::to_value(
            serde_json::from_value::<AttachmentHash>(
                json!({"name": "a", "sha1": "A94A8FE5CCB19BA61C4C0873D391E987982FBBD3"})
            )
            .expect("upper case reads")
        )
        .expect("the hash writes")["sha1"],
        "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3"
    );
    assert_eq!(
        refusal::<AttachmentHash>(&json!({"name": "a", "sha1": "a94a"})),
        r#"the part "a" does not hold 40 hexadecimal digits"#
    );
}

#[test]
fn checks_and_limits_write_their_fields() {
    writes(
        &AttachmentCheck::Differs("fattura.xml".to_owned()),
        &json!({"differs": "fattura.xml"}),
    );
    writes(&AttachmentCheck::NotSent(None), &json!({"not_sent": null}));
    writes(&TextLineEnds::CanonicalOrLf, &json!("canonical_or_lf"));
    writes(
        &Limits::GUARANTEED,
        &json!({"recipients": 50, "size_times_recipients": 30_000_000}),
    );
}
