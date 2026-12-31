//! Encoding scenarios: the pure helpers of the Transit subset, the base64
//! decoder and the multipart body — branches a live run cannot show one by one.

use penpotter_adapter_penpot::media::{decode_base64, multipart_body};
use penpotter_adapter_penpot::transit;
use serde_json::json;

#[test]
fn decode_base64_accepts_standard_url_safe_and_whitespace() {
    assert_eq!(decode_base64("aGVsbG8=").expect("hello"), b"hello".to_vec());
    assert_eq!(
        decode_base64("aGVs bG8=\n").expect("whitespace is ignored"),
        b"hello".to_vec()
    );
    assert_eq!(
        decode_base64("-_8=").expect("url-safe alphabet"),
        vec![0xfb, 0xff]
    );
}

#[test]
fn decode_base64_refuses_bad_characters_padding_and_truncation() {
    assert!(decode_base64("not base64!!").is_err(), "bad character");
    assert!(decode_base64("QQ==QQ==").is_err(), "data after padding");
    assert!(decode_base64("Q").is_err(), "truncated final group");
}

#[test]
fn multipart_body_frames_the_fields_and_the_file_part() {
    let body = multipart_body(
        "BOUND",
        &[
            ("file-id", "f-1".to_string()),
            ("name", "a.png".to_string()),
        ],
        "content",
        "a.png",
        "image/png",
        &[1, 2, 3],
    );
    let text = String::from_utf8_lossy(&body).to_string();
    assert!(
        text.starts_with(
            "--BOUND\r\nContent-Disposition: form-data; name=\"file-id\"\r\n\r\nf-1\r\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "Content-Disposition: form-data; name=\"content\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n"
        ),
        "{text}"
    );
    assert!(text.ends_with("\r\n--BOUND--\r\n"), "{text}");
    assert!(body.windows(3).any(|window| window == [1, 2, 3]));
}

#[test]
fn transit_kebab_keys_and_strings_follow_the_transit_codes() {
    assert_eq!(transit::kebab_key("strokeAlignment"), "stroke-alignment");
    assert_eq!(transit::kebab_key("fill-color"), "fill-color");
    assert_eq!(transit::text("plain"), json!("plain"));
    assert_eq!(transit::text("~starts"), json!("~~starts"));
    assert_eq!(transit::text("^caret"), json!("~^caret"));
}

#[test]
fn transit_value_encodes_enums_ids_and_nesting() {
    let value = json!({
        "stroke-color": "#000000",
        "strokeAlignment": "inner",
        "fill-image": { "id": "88888888-8888-4888-8888-888888888888", "name": "a.png" }
    });
    let text = transit::value(&value).to_string();
    assert!(text.contains("\"~:stroke-alignment\""), "{text}");
    assert!(text.contains("\"~:inner\""), "{text}");
    assert!(text.contains("\"~:fill-image\""), "{text}");
    assert!(
        text.contains("\"~u88888888-8888-4888-8888-888888888888\""),
        "an id-valued uuid is a ~u code: {text}"
    );
}

#[test]
fn transit_value_encodes_every_keyword_typed_enum_attribute() {
    let value = json!({
        "stroke-style": "dashed",
        "strokeCapStart": "round",
        "stroke-cap-end": "square-marker"
    });
    let text = transit::value(&value).to_string();
    assert!(text.contains("\"~:stroke-style\""), "{text}");
    assert!(text.contains("\"~:dashed\""), "{text}");
    assert!(text.contains("\"~:stroke-cap-start\""), "{text}");
    assert!(text.contains("\"~:round\""), "{text}");
    assert!(text.contains("\"~:stroke-cap-end\""), "{text}");
    assert!(text.contains("\"~:square-marker\""), "{text}");
}

#[test]
fn transit_value_encodes_a_gradient_type_as_a_keyword() {
    let value = json!({
        "fill-color-gradient": {
            "type": "linear",
            "start-x": 0, "start-y": 0, "end-x": 10, "end-y": 0, "width": 1,
            "stops": [
                { "color": "#000000", "offset": 0 },
                { "color": "#ffffff", "offset": 1 }
            ]
        }
    });
    let text = transit::value(&value).to_string();
    assert!(text.contains("\"~:fill-color-gradient\""), "{text}");
    assert!(text.contains("\"~:type\""), "{text}");
    assert!(text.contains("\"~:linear\""), "gradient type is a keyword: {text}");
    assert!(text.contains("\"~:stops\""), "{text}");
    assert!(text.contains("\"#000000\""), "a stop colour stays a string: {text}");
}

#[test]
fn keyword_values_are_validated_against_the_penpot_sets() {
    assert!(transit::needs_keyword_values(&[json!({"stroke-style": "dotted"})]));
    assert!(transit::needs_keyword_values(&[json!({
        "fill-color-gradient": { "type": "radial" }
    })]));
    assert!(!transit::needs_keyword_values(&[json!({"fill-color": "#000"})]));
    assert!(transit::validate_keyword_values(&[json!({"stroke-alignment": "center"})]).is_ok());
    assert!(transit::validate_keyword_values(&[json!({"stroke-cap-start": null})]).is_ok());

    let error = transit::validate_keyword_values(&[json!({"stroke-style": "wavy"})]).unwrap_err();
    assert!(error.contains("stroke-style"), "{error}");
    assert!(error.contains("wavy"), "{error}");
    assert!(error.contains("dashed"), "names the allowed set: {error}");

    let error = transit::validate_keyword_values(&[json!({
        "fill-color-gradient": { "type": "conic" }
    })])
    .unwrap_err();
    assert!(error.contains("fill-color-gradient.type"), "{error}");

    let error =
        transit::validate_keyword_values(&[json!({"fill-color-gradient": { "stops": [] }})])
            .unwrap_err();
    assert!(error.contains("required"), "{error}");
}

#[test]
fn mov_objects_change_encodes_keywords_uuids_and_the_index() {
    let change = transit::mov_objects_change(
        "22222222-2222-4222-8222-222222222222",
        "44444444-4444-4444-8444-444444444444",
        &["33333333-3333-4333-8333-333333333333".to_string()],
        Some(2),
    );
    let text = change.to_string();
    assert!(text.contains("\"~:type\""), "{text}");
    assert!(text.contains("\"~:mov-objects\""), "{text}");
    assert!(text.contains("\"~u22222222-2222-4222-8222-222222222222\""), "{text}");
    assert!(text.contains("\"~u44444444-4444-4444-8444-444444444444\""), "{text}");
    assert!(text.contains("\"~u33333333-3333-4333-8333-333333333333\""), "{text}");
    assert!(text.contains("\"~:index\""), "{text}");

    let without = transit::mov_objects_change(
        "22222222-2222-4222-8222-222222222222",
        "44444444-4444-4444-8444-444444444444",
        &["33333333-3333-4333-8333-333333333333".to_string()],
        None,
    )
    .to_string();
    assert!(!without.contains("index"), "{without}");
}
