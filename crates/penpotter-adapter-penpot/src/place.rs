//! Target resolution for the `add-obj` tools: the page and the parent frame a
//! new shape goes into.

use penpotter_core::PenpotterError;
use serde_json::Value;

use crate::args::Args;
use crate::files;

/// The page and the frame a new shape goes into: the named page (or the first
/// page) and the named frame (or the page's root frame). A frame of another
/// page is refused — it would make an inconsistent `add-obj`.
pub fn target_frame(
    file: &Value,
    file_id: &str,
    page_wanted: Option<&str>,
    frame_wanted: Option<&str>,
    args: &Args,
) -> Result<(String, String), PenpotterError> {
    let Some((page_id, root_frame)) = files::page_with_root(file, page_wanted)? else {
        return Err(args.invalid(&format!(
            "page {} is not in file {file_id}",
            page_wanted.unwrap_or("<first>")
        )));
    };
    let frame_id = match frame_wanted {
        Some(wanted) => {
            let Some(frame) = files::find_shape(file, wanted)? else {
                return Err(args.invalid(&format!(
                    "frame {wanted} is not in file {file_id}"
                )));
            };
            if frame.kind != "frame" {
                return Err(args.invalid(&format!("shape {wanted} is not a frame")));
            }
            if frame.page_id != page_id {
                return Err(args.invalid(&format!(
                    "frame {wanted} is not on page {page_id}"
                )));
            }
            wanted.to_string()
        }
        None => root_frame,
    };
    Ok((page_id, frame_id))
}

/// Refuses the page's root frame as the target of a shape write: its attributes
/// belong to the page, not to one shape. The root frame is resolved through
/// `files::root_frame_id` (nil UUID, page id, or the page's first frame), so all
/// three answer shapes are covered.
pub fn refuse_root_frame(
    args: &Args,
    file: &Value,
    shape: &files::ShapeRef,
) -> Result<(), PenpotterError> {
    let root = match files::find_page(file, &shape.page_id)? {
        Some(page) => files::root_frame_id(&shape.page_id, page),
        None => files::NIL_FRAME_ID.to_string(),
    };
    if shape.id == shape.page_id || shape.id == root || shape.id == files::NIL_FRAME_ID {
        return Err(args.invalid(&format!(
            "shape {} is the root frame of page {} and cannot be changed here",
            shape.id, shape.page_id
        )));
    }
    Ok(())
}
