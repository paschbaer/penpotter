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
fn mod_obj_set_transit_carries_uuid_lists() {
    let change = transit::mod_obj_set_transit(
        "22222222-2222-4222-8222-222222222222",
        "33333333-3333-4333-8333-333333333333",
        &[(
            "shapes",
            transit::uuid_list(&["44444444-4444-4444-8444-444444444444".to_string()]),
        )],
    );
    let text = change.to_string();
    assert!(text.contains("\"~:shapes\""), "{text}");
    assert!(
        text.contains("\"~u44444444-4444-4444-8444-444444444444\""),
        "{text}"
    );
}
