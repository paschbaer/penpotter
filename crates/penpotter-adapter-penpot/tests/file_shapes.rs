//! File-answer shape scenarios: pages as `pages-index` map or as `pages`
//! array, objects as map or array, and the diagnostics for an unknown shape.

mod support;

use penpotter_adapter_penpot::{diagnostics, files};
use serde_json::{json, Value};

const PAGE_ID: &str = "11111111-1111-4111-8111-111111111111";
const RECT_ID: &str = "22222222-2222-4222-8222-222222222222";

fn rect(shape_id: &str, name: &str) -> Value {
    json!({ "id": shape_id, "type": "rect", "name": name })
}

/// `pages-index` map with an `objects` map (the classic shape).
fn map_answer() -> Value {
    json!({
        "id": "33333333-3333-4333-8333-333333333333",
        "revn": 5,
        "vern": 1,
        "data": {
            "pages-index": {
                PAGE_ID: {
                    "name": "Page 1",
                    "objects": {
                        PAGE_ID: { "id": PAGE_ID, "type": "frame", "name": "Page 1" },
                        RECT_ID: rect(RECT_ID, "Rect 1")
                    }
                }
            }
        }
    })
}

/// `pages` array with an `objects` array (the newer format).
fn array_answer() -> Value {
    json!({
        "id": "33333333-3333-4333-8333-333333333333",
        "revn": 5,
        "vern": 1,
        "data": {
            "pages": [
                {
                    "id": PAGE_ID,
                    "name": "Page 1",
                    "objects": [
                        { "id": PAGE_ID, "type": "frame", "name": "Page 1" },
                        rect(RECT_ID, "Rect 1")
                    ]
                }
            ]
        }
    })
}

#[test]
fn pages_are_read_from_a_pages_index_map() {
    let pages = files::pages(&map_answer()).expect("pages listed");
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].id, PAGE_ID);
    assert_eq!(pages[0].name, "Page 1");
    assert_eq!(pages[0].objects, 2);
}

#[test]
fn pages_are_read_from_a_pages_array_with_object_arrays() {
    let pages = files::pages(&array_answer()).expect("pages listed");
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].id, PAGE_ID);
    assert_eq!(pages[0].objects, 2);
}

#[test]
fn the_first_non_frame_shape_is_selected_in_both_shapes() {
    for answer in [map_answer(), array_answer()] {
        let shape = files::select_shape(&answer)
            .expect("shape selection works")
            .expect("a shape exists");
        assert_eq!(shape.id, RECT_ID);
        assert_eq!(shape.page_id, PAGE_ID);
        assert_eq!(shape.kind, "rect");
        assert_eq!(shape.name, "Rect 1");
    }
}

#[test]
fn a_shape_is_found_by_id_in_both_shapes() {
    for answer in [map_answer(), array_answer()] {
        let found = files::find_shape(&answer, RECT_ID)
            .expect("answer readable")
            .expect("shape found");
        assert_eq!(found.name, "Rect 1");
        assert!(files::find_shape(&answer, "does-not-exist")
            .expect("answer readable")
            .is_none());
    }
}

#[test]
fn an_unknown_file_shape_is_reported_with_its_key_inventory() {
    let answer = json!({
        "id": "f",
        "revn": 1,
        "vern": 1,
        "data": { "pages-by-id": {} }
    });
    let error = files::pages(&answer).expect_err("shape not understood");
    assert!(error.text().contains("pages-index"), "{}", error.text());

    let lines = diagnostics::describe_file(&answer);
    let joined = lines.join("\n");
    assert!(joined.contains("data: pages-by-id:object(0)"), "{joined}");
    assert!(joined.contains("top-level:"), "{joined}");
}

#[test]
fn the_answer_without_data_is_reported_as_a_protocol_error() {
    let error = files::pages(&json!({ "id": "f" })).expect_err("no data");
    assert!(error.text().contains("`data`"), "{}", error.text());
}

#[test]
fn the_camel_case_pages_index_is_accepted() {
    // Observed live: the answer carries `data.pagesIndex` (camelCase) with a
    // `data.pages` array of page ids beside it.
    let file = json!({
        "id": "file-1",
        "revn": 63,
        "vern": 0,
        "data": {
            "pages": ["page-1"],
            "pagesIndex": {
                "page-1": {
                    "id": "page-1",
                    "name": "Page 1",
                    "objects": {
                        "page-1": { "id": "page-1", "type": "frame", "name": "Root" },
                        "rect-1": { "id": "rect-1", "type": "rect", "name": "Card" }
                    }
                }
            }
        }
    });

    let pages = files::pages(&file).expect("pages listed");
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].id, "page-1");
    assert_eq!(pages[0].name, "Page 1");
    assert_eq!(pages[0].objects, 2);

    let shapes = files::list_shapes(&file).expect("shapes listed");
    let names: Vec<&str> = shapes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Card"], "the root frame is not addressable");
}
