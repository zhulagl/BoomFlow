//! Drawing Number silk tool: derive the drawing number from the active design
//! file name, place native Allegro text with a selected Text Block on
//! BOARD GEOMETRY/SILKSCREEN_TOP, and undo the latest BoomFlow placement.

use std::{
    path::Path,
    sync::{LazyLock, Mutex},
};

use regex::Regex;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{
    bridge,
    error::{CommandError, CommandResult},
    util::{parse_skill_json_ok, run_blocking_command},
};

const TARGET_LAYER: &str = "BOARD GEOMETRY/SILKSCREEN_TOP";
const MAX_TEXT_CHARS: usize = 200;

static DRAWING_NUMBER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[-_])V\d{2}").expect("valid drawing number regex"));

#[derive(Debug, Clone)]
struct LastPlacement {
    design_name: String,
    job_id: String,
}

pub struct DrawingNumberState {
    last: Mutex<Option<LastPlacement>>,
}

impl DrawingNumberState {
    pub fn new() -> Self {
        Self {
            last: Mutex::new(None),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct PlaceArgs {
    text: String,
    block_id: i64,
    rotation: f64,
    justify: String,
    position_mode: String,
    x_mm: f64,
    y_mm: f64,
}

fn base_name(raw: &str) -> String {
    raw.rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string()
}

fn strip_extension(name: &str) -> String {
    match name.rfind('.') {
        Some(index) if index > 0 => name[..index].to_string(),
        _ => name.to_string(),
    }
}

/// Extract the drawing number from a PCB file name. The number runs from the
/// beginning through the last `V` + two digits token that starts at the string
/// start or after `-`/`_` and is not followed by another digit. If no such
/// token exists the full extension-less file name is returned.
fn extract_drawing_number(raw_file_name: &str) -> (String, bool) {
    let base = base_name(raw_file_name);
    let stem = strip_extension(&base);
    let bytes = stem.as_bytes();
    let last_match = DRAWING_NUMBER_RE
        .find_iter(&stem)
        .filter(|found| bytes.get(found.end()).map_or(true, |next| !next.is_ascii_digit()))
        .last();
    match last_match {
        Some(found) => (stem[..found.end()].to_string(), true),
        None => (stem, false),
    }
}

fn normalize_place_args(payload: &Value) -> CommandResult<PlaceArgs> {
    let text = payload
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if text.is_empty() {
        return Err(CommandError::new(
            "DRAWING_NUMBER_TEXT_EMPTY",
            "Drawing number text cannot be empty.",
            "Please enter a drawing number or let BoomFlow derive it from the design file name.",
        ));
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(CommandError::new(
            "DRAWING_NUMBER_TEXT_TOO_LONG",
            "Drawing number text is too long.",
            format!("Maximum {} characters are supported.", MAX_TEXT_CHARS),
        ));
    }
    if !text
        .chars()
        .all(|ch| ch.is_ascii() && !ch.is_ascii_control())
    {
        return Err(CommandError::new(
            "DRAWING_NUMBER_TEXT_INVALID",
            "Drawing number text must use ASCII letters, digits and symbols.",
            "Only single-line ASCII text is supported for the drawing number silk text.",
        ));
    }

    let block_id = payload
        .get("textBlockId")
        .and_then(Value::as_i64)
        .ok_or_else(|| {
            CommandError::new(
                "DRAWING_NUMBER_BLOCK_INVALID",
                "Select a Text Block before placing the drawing number.",
                "Payload.textBlockId must be a positive integer.",
            )
        })?;
    if block_id < 1 || block_id > 64 {
        return Err(CommandError::new(
            "DRAWING_NUMBER_BLOCK_INVALID",
            "Selected Text Block is out of range.",
            format!("Text block id {block_id} must be between 1 and 64."),
        ));
    }

    let rotation = payload
        .get("rotation")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if !rotation.is_finite() {
        return Err(CommandError::new(
            "DRAWING_NUMBER_ROTATION_INVALID",
            "Rotation must be a finite number.",
            String::new(),
        ));
    }

    let justify = payload
        .get("justify")
        .and_then(Value::as_str)
        .unwrap_or("left")
        .trim()
        .to_ascii_lowercase();
    if !matches!(justify.as_str(), "left" | "center" | "right") {
        return Err(CommandError::new(
            "DRAWING_NUMBER_JUSTIFY_INVALID",
            "Justify must be left, center or right.",
            format!("Received '{justify}'."),
        ));
    }

    let position_mode = payload
        .get("positionMode")
        .and_then(Value::as_str)
        .unwrap_or("pick")
        .trim()
        .to_ascii_lowercase();
    if !matches!(position_mode.as_str(), "pick" | "xy") {
        return Err(CommandError::new(
            "DRAWING_NUMBER_POSITION_MODE_INVALID",
            "Position mode must be pick or xy.",
            format!("Received '{position_mode}'."),
        ));
    }

    let (x_mm, y_mm) = if position_mode == "xy" {
        let x = payload.get("xMm").and_then(Value::as_f64).ok_or_else(|| {
            CommandError::new(
                "DRAWING_NUMBER_COORDINATES_INVALID",
                "Enter an X position in mm for XY placement.",
                "Payload.xMm must be a finite number.",
            )
        })?;
        let y = payload.get("yMm").and_then(Value::as_f64).ok_or_else(|| {
            CommandError::new(
                "DRAWING_NUMBER_COORDINATES_INVALID",
                "Enter a Y position in mm for XY placement.",
                "Payload.yMm must be a finite number.",
            )
        })?;
        if !x.is_finite() || !y.is_finite() {
            return Err(CommandError::new(
                "DRAWING_NUMBER_COORDINATES_INVALID",
                "X and Y positions must be finite numbers.",
                String::new(),
            ));
        }
        (x, y)
    } else {
        (0.0, 0.0)
    };

    Ok(PlaceArgs {
        text,
        block_id,
        rotation,
        justify,
        position_mode,
        x_mm,
        y_mm,
    })
}

fn skill_string_literal(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {}
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn skill_number_literal(value: f64) -> String {
    if !value.is_finite() {
        return "0.0".to_string();
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    let text = format!("{normalized}");
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

fn build_place_expression(args: &PlaceArgs, job_id: &str) -> String {
    format!(
        "boomflow_DrawingNumber_Place({}, {}, {}, {}, {}, {}, {}, {})",
        skill_string_literal(&args.text),
        args.block_id,
        skill_number_literal(args.rotation),
        skill_string_literal(&args.justify),
        skill_string_literal(&args.position_mode),
        skill_number_literal(args.x_mm),
        skill_number_literal(args.y_mm),
        skill_string_literal(job_id),
    )
}

fn undo_state_matches(state: &DrawingNumberState, design_name: &str) -> bool {
    match state.last.lock() {
        Ok(guard) => guard
            .as_ref()
            .map(|last| last.design_name == design_name)
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn decorate_context(state: &DrawingNumberState, parsed: &mut Value, design_path: &str, design_name: &str) {
    let file_name = if design_path.trim().is_empty() {
        base_name(design_name)
    } else {
        base_name(design_path)
    };
    let (drawing_number, matched) = extract_drawing_number(&file_name);
    let saved = !design_path.trim().is_empty() && Path::new(design_path).is_file();
    let undo_available = undo_state_matches(state, design_name);
    if let Some(object) = parsed.as_object_mut() {
        object.insert("fileName".to_string(), json!(file_name));
        object.insert("drawingNumber".to_string(), json!(drawing_number));
        object.insert("drawingNumberMatched".to_string(), json!(matched));
        object.insert("saved".to_string(), json!(saved));
        object.insert("targetLayer".to_string(), json!(TARGET_LAYER));
        object.insert("undoAvailable".to_string(), json!(undo_available));
    }
}

// ── Tauri commands ─────────────────────────────────────────────────────────

#[tauri::command]
pub async fn drawing_number_get_context(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let result = bridge::execute_allegro_expression(
            &app,
            "boomflow_DrawingNumber_GetCurrent()",
            Some("drawing_number"),
            Some("boomflow_DrawingNumber_GetCurrent"),
            false,
            30_000,
        )?;
        let mut parsed = parse_skill_json_ok(
            &result,
            "DRAWING_NUMBER_CONTEXT_INVALID",
            "Failed to read the drawing number context from Allegro.",
            "DRAWING_NUMBER_CONTEXT_FAILED",
            "Failed to read the drawing number context in Allegro.",
        )?;
        let design_path = parsed
            .get("designPath")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let design_name = parsed
            .get("designName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let state = app.state::<DrawingNumberState>();
        decorate_context(&state, &mut parsed, &design_path, &design_name);
        Ok(parsed)
    })
    .await
}

#[tauri::command]
pub async fn drawing_number_place(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let args = normalize_place_args(&payload)?;
        let job_id = Uuid::new_v4().simple().to_string();
        let expression = build_place_expression(&args, &job_id);
        let timeout_ms = if args.position_mode == "pick" {
            300_000
        } else {
            60_000
        };
        let result = bridge::execute_allegro_expression(
            &app,
            &expression,
            Some("drawing_number"),
            Some("boomflow_DrawingNumber_Place"),
            false,
            timeout_ms,
        )?;
        let mut parsed = parse_skill_json_ok(
            &result,
            "DRAWING_NUMBER_PLACE_INVALID",
            "Failed to place the drawing number in Allegro.",
            "DRAWING_NUMBER_PLACE_FAILED",
            "Failed to place the drawing number silk text in Allegro.",
        )?;
        let design_name = parsed
            .get("designName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let state = app.state::<DrawingNumberState>();
        {
            let mut guard = state.last.lock().map_err(|_| {
                CommandError::new(
                    "DRAWING_NUMBER_STATE_LOCK_FAILED",
                    "Drawing number undo state is unavailable.",
                    "The internal undo state lock is poisoned.",
                )
            })?;
            *guard = Some(LastPlacement {
                design_name: design_name.clone(),
                job_id,
            });
        }
        if let Some(object) = parsed.as_object_mut() {
            object.insert("undoAvailable".to_string(), Value::Bool(true));
        }
        Ok(parsed)
    })
    .await
}

#[tauri::command]
pub async fn drawing_number_undo(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let state = app.state::<DrawingNumberState>();
        let last = {
            let guard = state.last.lock().map_err(|_| {
                CommandError::new(
                    "DRAWING_NUMBER_STATE_LOCK_FAILED",
                    "Drawing number undo state is unavailable.",
                    "The internal undo state lock is poisoned.",
                )
            })?;
            guard.clone().ok_or_else(|| {
                CommandError::new(
                    "DRAWING_NUMBER_UNDO_UNAVAILABLE",
                    "No BoomFlow drawing-number placement is available to undo.",
                    "Only placements made in the current BoomFlow session can be undone.",
                )
            })?
        };
        let expression = format!(
            "boomflow_DrawingNumber_Undo({}, {})",
            skill_string_literal(&last.job_id),
            skill_string_literal(&last.design_name)
        );
        let result = bridge::execute_allegro_expression(
            &app,
            &expression,
            Some("drawing_number"),
            Some("boomflow_DrawingNumber_Undo"),
            false,
            30_000,
        )?;
        let mut parsed = parse_skill_json_ok(
            &result,
            "DRAWING_NUMBER_UNDO_INVALID",
            "Failed to undo the drawing number placement in Allegro.",
            "DRAWING_NUMBER_UNDO_FAILED",
            "Failed to undo the last BoomFlow drawing number text in Allegro.",
        )?;
        {
            let mut guard = state.last.lock().map_err(|_| {
                CommandError::new(
                    "DRAWING_NUMBER_STATE_LOCK_FAILED",
                    "Drawing number undo state is unavailable.",
                    "The internal undo state lock is poisoned.",
                )
            })?;
            *guard = None;
        }
        if let Some(object) = parsed.as_object_mut() {
            object.insert("undoAvailable".to_string(), Value::Bool(false));
            object.insert("layer".to_string(), json!(TARGET_LAYER));
        }
        Ok(parsed)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_drawing_number_from_last_vxx_token() {
        assert_eq!(
            extract_drawing_number("IM500-MAIN-PCB-V01-001b-20234.brd"),
            ("IM500-MAIN-PCB-V01".to_string(), true)
        );
        assert_eq!(
            extract_drawing_number("C:\\work\\EDA-V02.brd"),
            ("EDA-V02".to_string(), true)
        );
        assert_eq!(
            extract_drawing_number("REV_V03_test.brd"),
            ("REV_V03".to_string(), true)
        );
        assert_eq!(
            extract_drawing_number("IM500-V01-V02.brd"),
            ("IM500-V01-V02".to_string(), true)
        );
        assert_eq!(
            extract_drawing_number("V12.brd"),
            ("V12".to_string(), true)
        );
        assert_eq!(
            extract_drawing_number("FOO-V123.brd"),
            ("FOO-V123".to_string(), false)
        );
        assert_eq!(
            extract_drawing_number("FOO-V01A.brd"),
            ("FOO-V01".to_string(), true)
        );
        assert_eq!(
            extract_drawing_number("BOARD.brd"),
            ("BOARD".to_string(), false)
        );
        assert_eq!(
            extract_drawing_number("my-board-v01.brd"),
            ("my-board-v01".to_string(), false)
        );
    }

    #[test]
    fn strips_paths_and_uses_file_name_for_extraction() {
        assert_eq!(base_name("C:\\boards\\A-V01.brd"), "A-V01.brd");
        assert_eq!(base_name("/home/user/A-V02.brd"), "A-V02.brd");
        let (number, matched) = extract_drawing_number("/x/y/IM500-MAIN-PCB-V01-001b-20234.brd");
        assert!(matched);
        assert_eq!(number, "IM500-MAIN-PCB-V01");
    }

    #[test]
    fn validates_place_payload() {
        let valid = json!({
            "text": "IM500-MAIN-PCB-V01",
            "textBlockId": 3,
            "rotation": 90,
            "justify": "center",
            "positionMode": "xy",
            "xMm": 10.5,
            "yMm": -2.0
        });
        let args = normalize_place_args(&valid).expect("valid payload");
        assert_eq!(args.block_id, 3);
        assert_eq!(args.justify, "center");
        assert_eq!(args.position_mode, "xy");
        assert_eq!(args.x_mm, 10.5);
        assert_eq!(args.y_mm, -2.0);

        let pick = json!({"text": "X", "textBlockId": 1, "positionMode": "pick"});
        let args = normalize_place_args(&pick).expect("default pick payload");
        assert_eq!(args.justify, "left");
        assert_eq!(args.x_mm, 0.0);
        assert_eq!(args.y_mm, 0.0);
    }

    #[test]
    fn rejects_invalid_place_payloads() {
        let empty = json!({"text": "   ", "textBlockId": 1});
        assert!(normalize_place_args(&empty).is_err());

        let multiline = json!({"text": "A\nB", "textBlockId": 1});
        assert!(normalize_place_args(&multiline).is_err());

        let chinese = json!({"text": "图号-V01", "textBlockId": 1});
        assert!(normalize_place_args(&chinese).is_err());

        let bad_block = json!({"text": "A", "textBlockId": 0});
        assert!(normalize_place_args(&bad_block).is_err());

        let too_large_block = json!({"text": "A", "textBlockId": 65});
        assert!(normalize_place_args(&too_large_block).is_err());

        let missing_xy = json!({"text": "A", "textBlockId": 1, "positionMode": "xy"});
        assert!(normalize_place_args(&missing_xy).is_err());

        let bad_justify = json!({"text": "A", "textBlockId": 1, "justify": "top"});
        assert!(normalize_place_args(&bad_justify).is_err());

        let bad_mode = json!({"text": "A", "textBlockId": 1, "positionMode": "drag"});
        assert!(normalize_place_args(&bad_mode).is_err());
    }

    #[test]
    fn builds_safe_skill_expression() {
        let args = PlaceArgs {
            text: "A\"B\\C".to_string(),
            block_id: 2,
            rotation: 45.0,
            justify: "left".to_string(),
            position_mode: "pick".to_string(),
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let expr = build_place_expression(&args, "job123");
        assert!(expr.starts_with("boomflow_DrawingNumber_Place("));
        assert!(expr.contains("\"A\\\"B\\\\C\""));
        assert!(expr.contains("45.0"));
        assert!(expr.contains("\"job123\""));
    }

    #[test]
    fn undo_availability_tracks_design_name() {
        let state = DrawingNumberState::new();
        assert!(!undo_state_matches(&state, "board.brd"));
        *state.last.lock().unwrap() = Some(LastPlacement {
            design_name: "board.brd".to_string(),
            job_id: "abc".to_string(),
        });
        assert!(undo_state_matches(&state, "board.brd"));
        assert!(!undo_state_matches(&state, "other.brd"));
    }
}
