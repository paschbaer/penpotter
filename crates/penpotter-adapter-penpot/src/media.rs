//! Image write tool: upload a file media object and place it as an image fill.
//!
//! Penpot's `upload-file-media-object` takes a multipart body (`file-id`,
//! `is-local`, `name` and the file part `content`); the tool decodes the
//! base64 image, uploads it, then adds a rectangle whose single fill names the
//! uploaded media object and verifies the stored fill by reading the file back.

use penpotter_core::{ErrorCode, PenpotterError};
use serde_json::{json, Value};

use crate::args::Args;
use crate::change;
use crate::config::PenpotConfig;
use crate::edit;
use crate::files;
use crate::geometry;
use crate::objects::{rect_object, RectBox};
use crate::place;
use crate::response;
use crate::transport::{PenpotHttp, RawRequest};

/// Every tool name of this module, in catalog order.
pub const TOOL_NAMES: [&str; 1] = ["penpot_create_image"];

/// The RPC of the media upload.
pub const UPLOAD_RPC: &str = "upload-file-media-object";

/// Largest image the tool accepts, in decoded bytes.
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;

/// Runs one media tool and returns its JSON payload.
pub fn call(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    name: &str,
    args: &Value,
) -> Result<Value, PenpotterError> {
    match name {
        "penpot_create_image" => create_image(http, config, args),
        other => Err(PenpotterError::new(
            ErrorCode::ToolNotFound,
            format!("tool {other} is not a media tool"),
            false,
        )),
    }
}

/// Decodes standard base64 (RFC 4648): the `+`/`/` alphabet with `=` padding,
/// the url-safe `-`/`_` aliases and any whitespace ignored.
pub fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    let mut padded = false;
    for ch in text.chars() {
        if ch.is_ascii_whitespace() {
            continue;
        }
        if ch == '=' {
            padded = true;
            continue;
        }
        if padded {
            return Err("data follows the padding".to_string());
        }
        let value = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            'a'..='z' => ch as u32 - 'a' as u32 + 26,
            '0'..='9' => ch as u32 - '0' as u32 + 52,
            '+' | '-' => 62,
            '/' | '_' => 63,
            other => return Err(format!("invalid character '{other}'")),
        };
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    if bits >= 6 {
        return Err("truncated final group".to_string());
    }
    Ok(out)
}

/// Whether a multipart header value is safe: no quote, no CR/LF and no other
/// control character (the value ends up in a `Content-Disposition` line).
fn safe_header_text(text: &str) -> bool {
    !text.chars().any(|ch| ch == '"' || ch.is_control())
}

/// Whether a media type has the strict `type/subtype` shape the upload part
/// carries (letters, digits and `+`, `-`, `.`); parameters are not accepted.
fn valid_mime(mime: &str) -> bool {
    let Some((kind, subtype)) = mime.split_once('/') else {
        return false;
    };
    !kind.is_empty()
        && !subtype.is_empty()
        && !subtype.contains('/')
        && mime
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '+' | '-' | '.'))
}

/// The `multipart/form-data` body of one upload: the text fields, then the
/// file part.
pub fn multipart_body(
    boundary: &str,
    fields: &[(&str, String)],
    file_field: &str,
    filename: &str,
    mime: &str,
    file: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, value) in fields {
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    out.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    out.extend_from_slice(file);
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}

/// Uploads one image (`upload-file-media-object`) and answers Penpot's media
/// object.
fn upload_media(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    name: &str,
    mime: &str,
    bytes: &[u8],
) -> Result<Value, PenpotterError> {
    let boundary = format!("----penpotter{}", files::new_uuid()?);
    let fields = [
        ("file-id", file_id.to_string()),
        ("is-local", "false".to_string()),
        ("name", name.to_string()),
    ];
    let body = multipart_body(&boundary, &fields, "content", name, mime, bytes);
    let request = RawRequest {
        url: config.endpoint(UPLOAD_RPC),
        token: config.token().to_string(),
        content_type: format!("multipart/form-data; boundary={boundary}"),
        body,
    };
    let answer = http
        .post_raw(&request)
        .map_err(|error| response::with_url(response::from_transport_error(error), &request.url))?;
    if !(200..300).contains(&answer.status) {
        return Err(response::with_url(
            response::error_for_status(answer.status, &answer.body),
            &request.url,
        ));
    }
    Ok(answer.body)
}

/// The image fill map of an uploaded media object.
fn image_fill(media: &Value, requested_name: &str, mime: &str, width: f64, height: f64) -> Value {
    let media_id = media.get("id").and_then(Value::as_str).unwrap_or_default();
    let name = media
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(requested_name);
    let mtype = media.get("mtype").and_then(Value::as_str).unwrap_or(mime);
    // Penpot types the image size as an integer: a float in the map is
    // rejected by the fill schema (`fill-image :width`).
    let media_width = media
        .get("width")
        .and_then(Value::as_f64)
        .unwrap_or(width)
        .round() as i64;
    let media_height = media
        .get("height")
        .and_then(Value::as_f64)
        .unwrap_or(height)
        .round() as i64;
    json!({
        "fill-image": {
            "id": media_id,
            "name": name,
            "width": media_width,
            "height": media_height,
            "mtype": mtype,
            "keep-aspect-ratio": true,
        },
        "fill-opacity": 1,
    })
}

/// Uploads the base64 image and adds one rectangle whose fill names the
/// uploaded media object; the stored shape and its fill are verified by
/// reading the file back.
fn create_image(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    args: &Value,
) -> Result<Value, PenpotterError> {
    let args = Args::new("penpot_create_image", args)?;
    args.allow(&[
        "fileId", "pageId", "frameId", "name", "data", "mimeType", "x", "y", "width", "height",
    ])?;
    let file_id = args.required_string("fileId")?;
    let name = args.required_name()?;
    let data = args.required_string("data")?;
    let mime = args
        .optional_string("mimeType")?
        .unwrap_or_else(|| "image/png".to_string());
    if !safe_header_text(&name) {
        return Err(args.invalid(
            "argument name must not contain quotes or control characters (it names the uploaded file)",
        ));
    }
    if !valid_mime(&mime) {
        return Err(args.invalid(&format!(
            "argument mimeType {mime} is not a media type (expected type/subtype, e.g. image/png)"
        )));
    }
    let rect = RectBox {
        x: args.required_number("x")?,
        y: args.required_number("y")?,
        width: args.required_number("width")?,
        height: args.required_number("height")?,
    };
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Err(args.invalid("width and height must be greater than zero"));
    }
    // Bound the input before decoding: the decoded cap must not come after an
    // allocation of three quarters of an arbitrarily large argument.
    if data.len() > MAX_IMAGE_BYTES / 3 * 4 + 8192 {
        return Err(args.invalid(&format!(
            "argument data is too large: the image is limited to {MAX_IMAGE_BYTES} decoded bytes"
        )));
    }
    let bytes = decode_base64(&data)
        .map_err(|message| args.invalid(&format!("argument data is not valid base64: {message}")))?;
    if bytes.is_empty() {
        return Err(args.invalid("argument data decodes to an empty image"));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(args.invalid(&format!(
            "the image exceeds {MAX_IMAGE_BYTES} decoded bytes"
        )));
    }
    let page_wanted = args.optional_string("pageId")?;
    let frame_wanted = args.optional_string("frameId")?;

    // Read the file first: a bad target fails before anything is uploaded.
    let before = change::get_file(http, config, &file_id)?;
    let revision = files::parse_revision(&before)?;
    let (page_id, frame_id) = place::target_frame(
        &before,
        &revision.id,
        page_wanted.as_deref(),
        frame_wanted.as_deref(),
        &args,
    )?;

    let media = upload_media(http, config, &file_id, &name, &mime, &bytes)?;
    let media_id = media
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            PenpotterError::new(
                ErrorCode::UpstreamProtocol,
                format!("{UPLOAD_RPC} answered without a media id"),
                false,
            )
        })?
        .to_string();

    let shape_id = files::new_uuid()?;
    let mut object = rect_object(&shape_id, &page_id, &frame_id, &name, rect);
    object["fills"] = json!([image_fill(&media, &name, &mime, rect.width, rect.height)]);
    let add = files::add_obj(&shape_id, &page_id, &frame_id, object);
    let back = edit::apply(http, config, &file_id, &revision, &[add])?;

    let stored = files::find_shape_object(&back.file, &shape_id)?;
    let verified = stored.is_some_and(|object| {
        geometry::geometry_matches(object, rect)
            && object
                .get("fills")
                .and_then(Value::as_array)
                .is_some_and(|fills| {
                    fills.iter().any(|fill| {
                        ["fill-image", "fillImage"].iter().any(|key| {
                            fill.get(*key)
                                .and_then(|image| image.get("id"))
                                .and_then(Value::as_str)
                                == Some(media_id.as_str())
                        })
                    })
                })
    });
    let stored_mime = media
        .get("mtype")
        .and_then(Value::as_str)
        .unwrap_or(&mime)
        .to_string();
    Ok(json!({
        "fileId": back.revision.id,
        "shapeId": shape_id,
        "pageId": page_id,
        "frameId": frame_id,
        "name": name,
        "mediaId": media_id,
        "mimeType": stored_mime,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        "verified": verified,
        "revnBefore": revision.revn,
        "revnAfter": back.revision.revn,
    }))
}
