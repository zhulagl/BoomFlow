//! Footprint Check: read-only Allegro board footprint inspection, specs, screenshots and reports.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::{
    bridge,
    error::{CommandError, CommandResult},
    portable, settings,
    util::{parse_skill_json_ok, run_blocking_command, string_field},
};

const FC_TEMPLATE_SCHEMA_VERSION: u32 = 2;
const FC_LEGACY_TEMPLATE_SCHEMA_VERSION: u32 = 1;
const FC_INDEX_SCHEMA_VERSION: u32 = 1;
const FC_REPORT_VERSION: u32 = 1;
const FC_EXPORT_FORMAT: &str = "boomflow-footprint-check-template";
const FC_EXPORT_FORMAT_VERSION: u32 = 1;
const FC_REPORT_FORMAT: &str = "boomflow-footprint-check-report";
const FC_SKILL_TOOL: &str = "footprint_check";
const FC_SKILL_GUARD: &str = "boomflow_FootprintCheck_ReadBoard";
const FC_PROGRESS_EVENT: &str = "footprint-check-progress";

const FC_SOURCE_DATASHEET: &str = "datasheet";
const FC_SOURCE_DESIGN_SPEC: &str = "design_spec";
const FC_SOURCE_UNSPECIFIED: &str = "unspecified";
const FC_KIND_NUMERIC: &str = "numeric";
const FC_KIND_ENUM: &str = "enum";
const FC_KIND_BOOLEAN: &str = "boolean";
const FC_KIND_TEXT: &str = "text";
const FC_KIND_POINT: &str = "point";
const FC_KIND_MODEL3D: &str = "model3d";
const FC_CATEGORY_ELECTRICAL: &str = "electrical";
const FC_CATEGORY_EXPOSED: &str = "exposed";
const FC_CATEGORY_LOCATING_HOLE: &str = "locating_hole";
const FC_CATEGORY_MECHANICAL_PIN: &str = "mechanical_pin";
const FC_CATEGORY_BODY: &str = "body";
const FC_CATEGORY_MODEL3D: &str = "model3d";
const FC_CATEGORY_SILK_OUTLINE: &str = "silk_outline";
const FC_CATEGORY_PIN1_MARKER: &str = "pin1_marker";
const FC_CATEGORY_REFDES: &str = "refdes";
const FC_CATEGORY_ORIGIN: &str = "origin";
const FC_CATEGORY_CUSTOM: &str = "custom";

const FC_MAX_TEMPLATE_NAME_CHARS: usize = 120;
const FC_MAX_FOOTPRINT_NAME_CHARS: usize = 200;
const FC_MAX_DESCRIPTION_CHARS: usize = 4000;
const FC_MAX_PARAMS: usize = 100;
const FC_MAX_LABEL_CHARS: usize = 120;
const FC_MAX_NOTES_CHARS: usize = 2000;
const FC_MAX_UNIT_CHARS: usize = 16;
const FC_MAX_IMAGES: usize = 8;
const FC_MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const FC_MAX_TOTAL_IMAGE_BYTES: usize = 20 * 1024 * 1024;
const FC_MAX_IMPORT_BYTES: usize = 35_000_000;
const FC_MAX_BASE64_IMAGE_CHARS: usize = 14_500_000;
const FC_MAX_IMAGE_DIMENSION: u32 = 16_384;
const FC_MAX_IMAGE_PIXELS: u64 = 50_000_000;
const MIL_PER_MM: f64 = 39.370_078_740_157_48;
const FC_BUILTIN_PARAM_KEYS: &[&str] = &[
    "padWidth",
    "padHeight",
    "exposedPadWidth",
    "exposedPadHeight",
    "pitch",
    "rowSpan",
    "colSpan",
    "overallSpanX",
    "overallSpanY",
    "padShape",
    "exposedPadShape",
    "holeDiameter",
    "slotLength",
    "slotWidth",
    "padEdgeGap",
    "exposedPadGap",
    "locatingHoleCount",
    "locatingHoleDiameter",
    "locatingHoleSlotLength",
    "locatingHoleSlotWidth",
    "locatingHolePosition",
    "mechanicalPinCount",
    "mechanicalPinWidth",
    "mechanicalPinHeight",
    "mechanicalPinDiameter",
    "mechanicalPinShape",
    "mechanicalPinPosition",
    "placeBoundPresent",
    "placeBoundWidth",
    "placeBoundHeight",
    "assemblyBodyPresent",
    "assemblyBodyWidth",
    "assemblyBodyHeight",
    "model3dPresent",
    "model3dEnvelopeX",
    "model3dEnvelopeY",
    "model3dEnvelopeZ",
    "model3dOffsetX",
    "model3dOffsetY",
    "model3dOffsetZ",
    "model3dRotation",
    "model3dScale",
    "silkOutlinePresent",
    "silkOutlineLineWidth",
    "silkOutlineWidth",
    "silkOutlineHeight",
    "silkOutlineBodyOffset",
    "silkOutlinePadClearance",
    "pin1MarkerPresent",
    "pin1MarkerType",
    "pin1MarkerLineWidth",
    "pin1MarkerSize",
    "pin1MarkerPosition",
    "pin1MarkerPadClearance",
    "refdesSilkPresent",
    "refdesAssemblyPresent",
    "refdesTextMatchesRefdes",
    "refdesTextHeight",
    "refdesTextLineWidth",
    "refdesRotation",
    "refdesPlacement",
    "refdesInsidePlaceBound",
    "refdesPadClearance",
    "originConvention",
    "originOffsetX",
    "originOffsetY",
];
const FC_PAD_CLASS_PERIPHERAL: &str = "peripheral";
const FC_PAD_CLASS_EXPOSED: &str = "exposed";
const FC_PAD_CLASS_MECHANICAL: &str = "mechanical";
const FC_PAD_CLASS_LOCATING_HOLE: &str = "locating_hole";
const FC_MAX_ROLE_PIN_ENTRIES: usize = 256;
const FC_MAX_ROLE_PIN_CHARS: usize = 64;
const FC_MAX_EXPOSED_PIN_ENTRIES: usize = FC_MAX_ROLE_PIN_ENTRIES;
const FC_MAX_EXPOSED_PIN_CHARS: usize = FC_MAX_ROLE_PIN_CHARS;
const FC_MAX_POINT_TARGETS: usize = 128;
const FC_MAX_STANDARD_REF_CHARS: usize = 300;
const FC_SKILL_PRECISION_MM_TOL: f64 = 0.02;
const FC_IMAGE_DEFAULT_OPACITY: f64 = 0.6;
const FC_IMAGE_DEFAULT_SCALE: f64 = 1.0;

#[derive(Debug, Clone, Copy)]
struct BuiltinParamMeta {
    source: &'static str,
    kind: &'static str,
    category: &'static str,
}

fn builtin_param_meta(key: &str) -> Option<BuiltinParamMeta> {
    let meta = match key {
        "padWidth" | "padHeight" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_ELECTRICAL,
        },
        "exposedPadWidth" | "exposedPadHeight" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_EXPOSED,
        },
        "pitch" | "rowSpan" | "colSpan" | "overallSpanX" | "overallSpanY"
        | "holeDiameter" | "slotLength" | "slotWidth" | "padEdgeGap" | "exposedPadGap" => {
            BuiltinParamMeta {
                source: FC_SOURCE_DATASHEET,
                kind: FC_KIND_NUMERIC,
                category: FC_CATEGORY_ELECTRICAL,
            }
        }
        "padShape" | "exposedPadShape" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_ENUM,
            category: if key == "exposedPadShape" {
                FC_CATEGORY_EXPOSED
            } else {
                FC_CATEGORY_ELECTRICAL
            },
        },
        "locatingHoleCount" | "locatingHoleDiameter" | "locatingHoleSlotLength"
        | "locatingHoleSlotWidth" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_LOCATING_HOLE,
        },
        "locatingHolePosition" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_POINT,
            category: FC_CATEGORY_LOCATING_HOLE,
        },
        "mechanicalPinCount" | "mechanicalPinWidth" | "mechanicalPinHeight"
        | "mechanicalPinDiameter" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_MECHANICAL_PIN,
        },
        "mechanicalPinShape" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_ENUM,
            category: FC_CATEGORY_MECHANICAL_PIN,
        },
        "mechanicalPinPosition" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_POINT,
            category: FC_CATEGORY_MECHANICAL_PIN,
        },
        "placeBoundPresent" | "assemblyBodyPresent" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_BOOLEAN,
            category: FC_CATEGORY_BODY,
        },
        "placeBoundWidth" | "placeBoundHeight" | "assemblyBodyWidth"
        | "assemblyBodyHeight" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_BODY,
        },
        "model3dPresent" => BuiltinParamMeta {
            source: FC_SOURCE_DATASHEET,
            kind: FC_KIND_BOOLEAN,
            category: FC_CATEGORY_MODEL3D,
        },
        "model3dEnvelopeX" | "model3dEnvelopeY" | "model3dEnvelopeZ" | "model3dOffsetX"
        | "model3dOffsetY" | "model3dOffsetZ" | "model3dRotation" | "model3dScale" => {
            BuiltinParamMeta {
                source: FC_SOURCE_DATASHEET,
                kind: FC_KIND_NUMERIC,
                category: FC_CATEGORY_MODEL3D,
            }
        }
        "silkOutlinePresent" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_BOOLEAN,
            category: FC_CATEGORY_SILK_OUTLINE,
        },
        "silkOutlineLineWidth" | "silkOutlineWidth" | "silkOutlineHeight"
        | "silkOutlineBodyOffset" | "silkOutlinePadClearance" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_SILK_OUTLINE,
        },
        "pin1MarkerPresent" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_BOOLEAN,
            category: FC_CATEGORY_PIN1_MARKER,
        },
        "pin1MarkerType" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_ENUM,
            category: FC_CATEGORY_PIN1_MARKER,
        },
        "pin1MarkerLineWidth" | "pin1MarkerSize" | "pin1MarkerPadClearance" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_PIN1_MARKER,
        },
        "pin1MarkerPosition" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_POINT,
            category: FC_CATEGORY_PIN1_MARKER,
        },
        "refdesSilkPresent" | "refdesAssemblyPresent" | "refdesTextMatchesRefdes"
        | "refdesInsidePlaceBound" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_BOOLEAN,
            category: FC_CATEGORY_REFDES,
        },
        "refdesTextHeight" | "refdesTextLineWidth" | "refdesPadClearance" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_REFDES,
        },
        "refdesRotation" | "refdesPlacement" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_ENUM,
            category: FC_CATEGORY_REFDES,
        },
        "originConvention" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_ENUM,
            category: FC_CATEGORY_ORIGIN,
        },
        "originOffsetX" | "originOffsetY" => BuiltinParamMeta {
            source: FC_SOURCE_DESIGN_SPEC,
            kind: FC_KIND_NUMERIC,
            category: FC_CATEGORY_ORIGIN,
        },
        _ => return None,
    };
    Some(meta)
}

fn is_count_or_scale_key(key: &str) -> bool {
    matches!(
        key,
        "locatingHoleCount" | "mechanicalPinCount" | "model3dScale"
    )
}

fn is_origin_offset_key(key: &str) -> bool {
    matches!(key, "originOffsetX" | "originOffsetY")
}

fn is_role_numeric_key(key: &str) -> bool {
    matches!(
        key,
        "locatingHoleCount"
            | "locatingHoleDiameter"
            | "locatingHoleSlotLength"
            | "locatingHoleSlotWidth"
            | "mechanicalPinCount"
            | "mechanicalPinWidth"
            | "mechanicalPinHeight"
            | "mechanicalPinDiameter"
    )
}

fn is_allowed_origin_convention(token: &str) -> bool {
    matches!(
        token,
        "body_center"
            | "place_bound_center"
            | "assembly_center"
            | "pin1"
            | "pad_array_center"
    )
}

fn split_tokens(value: &str) -> Vec<String> {
    value
        .split(|ch: char| matches!(ch, ',' | ';' | '|' | '/' | ' ' | '\t'))
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

fn fc_error(
    code: impl Into<String>,
    message: impl Into<String>,
    detail: impl Into<String>,
) -> CommandError {
    CommandError::new(code, message, detail)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn default_true() -> bool {
    true
}

fn default_unit() -> String {
    "mm".to_string()
}

fn default_schema_version() -> u32 {
    FC_TEMPLATE_SCHEMA_VERSION
}

fn default_opacity() -> f64 {
    FC_IMAGE_DEFAULT_OPACITY
}

fn default_scale() -> f64 {
    FC_IMAGE_DEFAULT_SCALE
}

fn trim_lower(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn trim_upper(value: &str) -> String {
    value.trim().to_ascii_uppercase()
}

fn canonical_key(value: &str) -> String {
    value.trim().to_ascii_uppercase()
}

fn is_exposed_param_key(key: &str) -> bool {
    matches!(
        key,
        "exposedPadWidth" | "exposedPadHeight" | "exposedPadShape"
    )
}

fn char_count(value: &str) -> usize {
    value.chars().count()
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

// -- Encoding / hashing helpers ---------------------------------------------

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    let mut index = 0usize;
    while index + 3 <= bytes.len() {
        let value = ((bytes[index] as u32) << 16)
            | ((bytes[index + 1] as u32) << 8)
            | (bytes[index + 2] as u32);
        out.push(B64_TABLE[((value >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((value >> 12) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((value >> 6) & 0x3F) as usize] as char);
        out.push(B64_TABLE[(value & 0x3F) as usize] as char);
        index += 3;
    }
    let remaining = bytes.len() - index;
    if remaining == 1 {
        let value = (bytes[index] as u32) << 16;
        out.push(B64_TABLE[((value >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((value >> 12) & 0x3F) as usize] as char);
        out.push('=');
        out.push('=');
    } else if remaining == 2 {
        let value = ((bytes[index] as u32) << 16) | ((bytes[index + 1] as u32) << 8);
        out.push(B64_TABLE[((value >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((value >> 12) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((value >> 6) & 0x3F) as usize] as char);
        out.push('=');
    }
    out
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|byte| !matches!(byte, b' ' | b'\n' | b'\r' | b'\t'))
        .collect();
    if cleaned.is_empty() {
        return Err("Image data is empty.".to_string());
    }
    if cleaned.len() > FC_MAX_BASE64_IMAGE_CHARS {
        return Err("Image data exceeds the base64 size limit.".to_string());
    }
    let mut output = Vec::with_capacity(cleaned.len() / 4 * 3);
    let mut index = 0usize;
    let mut saw_padding = false;
    while index < cleaned.len() {
        let remaining = cleaned.len() - index;
        if remaining >= 4 {
            let c0 = cleaned[index];
            let c1 = cleaned[index + 1];
            let c2 = cleaned[index + 2];
            let c3 = cleaned[index + 3];
            let v0 = base64_value(c0).ok_or_else(|| "Invalid base64 character.".to_string())?;
            let v1 = base64_value(c1).ok_or_else(|| "Invalid base64 character.".to_string())?;
            if c2 == b'=' {
                if c3 != b'=' || remaining != 4 || saw_padding {
                    return Err("Invalid base64 padding.".to_string());
                }
                output.push((v0 << 2) | (v1 >> 4));
                saw_padding = true;
                index += 4;
                continue;
            }
            let v2 = base64_value(c2).ok_or_else(|| "Invalid base64 character.".to_string())?;
            if c3 == b'=' {
                if remaining != 4 || saw_padding {
                    return Err("Invalid base64 padding.".to_string());
                }
                output.push((v0 << 2) | (v1 >> 4));
                output.push((v1 << 4) | (v2 >> 2));
                saw_padding = true;
                index += 4;
                continue;
            }
            let v3 = base64_value(c3).ok_or_else(|| "Invalid base64 character.".to_string())?;
            if saw_padding {
                return Err("Data found after base64 padding.".to_string());
            }
            output.push((v0 << 2) | (v1 >> 4));
            output.push((v1 << 4) | (v2 >> 2));
            output.push((v2 << 6) | v3);
            index += 4;
        } else if remaining == 2 || remaining == 3 {
            if saw_padding {
                return Err("Data found after base64 padding.".to_string());
            }
            let v0 = base64_value(cleaned[index]).ok_or_else(|| "Invalid base64 character.".to_string())?;
            let v1 = base64_value(cleaned[index + 1]).ok_or_else(|| "Invalid base64 character.".to_string())?;
            output.push((v0 << 2) | (v1 >> 4));
            if remaining == 3 {
                let v2 = base64_value(cleaned[index + 2]).ok_or_else(|| "Invalid base64 character.".to_string())?;
                output.push((v1 << 4) | (v2 >> 2));
            }
            index += remaining;
        } else {
            return Err("Invalid base64 length.".to_string());
        }
    }
    Ok(output)
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn le_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn le_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

// -- Image validation -------------------------------------------------------

#[derive(Debug, Clone)]
struct ValidatedImage {
    bytes: Vec<u8>,
    mime_type: String,
    extension: String,
    width: u32,
    height: u32,
    sha256: String,
}

fn validate_image_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Image dimensions must be greater than zero.".to_string());
    }
    if width > FC_MAX_IMAGE_DIMENSION || height > FC_MAX_IMAGE_DIMENSION {
        return Err(format!(
            "Image dimensions exceed the {} px limit.",
            FC_MAX_IMAGE_DIMENSION
        ));
    }
    if (width as u64) * (height as u64) > FC_MAX_IMAGE_PIXELS {
        return Err("Image pixel count exceeds the limit.".to_string());
    }
    Ok(())
}

fn parse_png_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < 33 || !bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Err("PNG signature or header is invalid.".to_string());
    }
    if &bytes[12..16] != b"IHDR" {
        return Err("PNG is missing the IHDR chunk.".to_string());
    }
    let width = be_u32(bytes, 16).ok_or_else(|| "PNG width is unreadable.".to_string())?;
    let height = be_u32(bytes, 20).ok_or_else(|| "PNG height is unreadable.".to_string())?;
    validate_image_dimensions(width, height)?;
    if let Ok(decoded) = image::load_from_memory_with_format(bytes, image::ImageFormat::Png) {
        let decoded_width = decoded.width();
        let decoded_height = decoded.height();
        validate_image_dimensions(decoded_width, decoded_height)?;
        return Ok((decoded_width, decoded_height));
    }
    Err("PNG image data cannot be decoded.".to_string())
}

fn parse_jpeg_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err("JPEG signature is invalid.".to_string());
    }
    let mut index = 2usize;
    let mut dimensions: Option<(u32, u32)> = None;
    let mut saw_scan = false;
    while index < bytes.len() {
        while index < bytes.len() && bytes[index] == 0xFF {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let marker = bytes[index];
        index += 1;
        if marker == 0x00 {
            return Err("JPEG contains an unexpected marker.".to_string());
        }
        if marker == 0xD9 {
            if saw_scan {
                if let Some((width, height)) = dimensions {
                    validate_image_dimensions(width, height)?;
                    return Ok((width, height));
                }
            }
            return Err("JPEG ended before image dimensions were found.".to_string());
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if index + 2 > bytes.len() {
            return Err("JPEG segment length is truncated.".to_string());
        }
        let segment_length = be_u16(bytes, index).ok_or_else(|| "JPEG segment length is truncated.".to_string())? as usize;
        if segment_length < 2 || index + segment_length > bytes.len() {
            return Err("JPEG segment length is invalid.".to_string());
        }
        if marker == 0xDA {
            if dimensions.is_none() {
                return Err("JPEG scan starts before a frame header.".to_string());
            }
            saw_scan = true;
            index += segment_length;
            let mut found_next_marker = false;
            while index < bytes.len() {
                if bytes[index] == 0xFF {
                    let mut next = index + 1;
                    while next < bytes.len() && bytes[next] == 0xFF {
                        next += 1;
                    }
                    if next >= bytes.len() {
                        return Err("JPEG scan data is truncated.".to_string());
                    }
                    let scan_marker = bytes[next];
                    if scan_marker == 0x00 || (0xD0..=0xD7).contains(&scan_marker) {
                        index = next + 1;
                        continue;
                    }
                    if scan_marker == 0xD9 {
                        if let Some((width, height)) = dimensions {
                            validate_image_dimensions(width, height)?;
                            return Ok((width, height));
                        }
                        return Err("JPEG frame dimensions are missing.".to_string());
                    }
                    index = next - 1;
                    found_next_marker = true;
                    break;
                }
                index += 1;
            }
            if !found_next_marker {
                return Err("JPEG is missing an end-of-image marker.".to_string());
            }
            continue;
        }
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            if segment_length < 8 {
                return Err("JPEG frame header is too short.".to_string());
            }
            let precision = bytes[index + 2];
            if precision == 0 {
                return Err("JPEG sample precision is invalid.".to_string());
            }
            let height = be_u16(bytes, index + 3).ok_or_else(|| "JPEG height is unreadable.".to_string())? as u32;
            let width = be_u16(bytes, index + 5).ok_or_else(|| "JPEG width is unreadable.".to_string())? as u32;
            validate_image_dimensions(width, height)?;
            dimensions = Some((width, height));
        }
        index += segment_length;
    }
    Err("JPEG is missing an end-of-image marker.".to_string())
}

fn parse_webp_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < 16 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err("WebP signature is invalid.".to_string());
    }
    let riff_size = le_u32(bytes, 4).ok_or_else(|| "WebP RIFF size is unreadable.".to_string())? as usize;
    if riff_size < 4 {
        return Err("WebP RIFF size is invalid.".to_string());
    }
    let end = 8usize
        .checked_add(riff_size)
        .ok_or_else(|| "WebP RIFF size is invalid.".to_string())?;
    if end > bytes.len() {
        return Err("WebP file is truncated.".to_string());
    }
    let mut index = 12usize;
    let mut dimensions: Option<(u32, u32)> = None;
    let mut saw_bitstream = false;
    let mut saw_animation_frame = false;
    while index + 8 <= end {
        let fourcc = &bytes[index..index + 4];
        let chunk_size = le_u32(bytes, index + 4).ok_or_else(|| "WebP chunk size is unreadable.".to_string())? as usize;
        let data_start = index + 8;
        let data_end = data_start
            .checked_add(chunk_size)
            .ok_or_else(|| "WebP chunk size is invalid.".to_string())?;
        if data_end > end {
            return Err("WebP chunk is truncated.".to_string());
        }
        match fourcc {
            b"VP8X" => {
                if chunk_size < 10 {
                    return Err("WebP VP8X header is too short.".to_string());
                }
                let width_minus_one = (bytes[data_start + 4] as u32)
                    | ((bytes[data_start + 5] as u32) << 8)
                    | ((bytes[data_start + 6] as u32) << 16);
                let height_minus_one = (bytes[data_start + 7] as u32)
                    | ((bytes[data_start + 8] as u32) << 8)
                    | ((bytes[data_start + 9] as u32) << 16);
                let width = width_minus_one + 1;
                let height = height_minus_one + 1;
                validate_image_dimensions(width, height)?;
                dimensions = Some((width, height));
            }
            b"VP8L" => {
                if chunk_size < 5 || bytes[data_start] != 0x2F {
                    return Err("WebP VP8L header is invalid.".to_string());
                }
                let bits = le_u32(bytes, data_start + 1).ok_or_else(|| "WebP VP8L header is unreadable.".to_string())?;
                let width = (bits & 0x3FFF) + 1;
                let height = ((bits >> 14) & 0x3FFF) + 1;
                validate_image_dimensions(width, height)?;
                dimensions = Some((width, height));
                saw_bitstream = true;
            }
            b"VP8 " => {
                if chunk_size < 10 {
                    return Err("WebP VP8 header is too short.".to_string());
                }
                if bytes[data_start] & 0x01 != 0 {
                    return Err("WebP VP8 chunk is not a key frame.".to_string());
                }
                if bytes[data_start + 3..data_start + 6] != [0x9D, 0x01, 0x2A] {
                    return Err("WebP VP8 start code is invalid.".to_string());
                }
                let width = (le_u16(bytes, data_start + 6).ok_or_else(|| "WebP VP8 width is unreadable.".to_string())? & 0x3FFF) as u32;
                let height = (le_u16(bytes, data_start + 8).ok_or_else(|| "WebP VP8 height is unreadable.".to_string())? & 0x3FFF) as u32;
                validate_image_dimensions(width, height)?;
                dimensions = Some((width, height));
                saw_bitstream = true;
            }
            b"ANMF" => {
                saw_animation_frame = true;
            }
            _ => {}
        }
        let padded_end = data_end + (chunk_size & 1);
        if padded_end > end {
            return Err("WebP chunk padding is truncated.".to_string());
        }
        index = padded_end;
    }
    if !saw_bitstream && !saw_animation_frame {
        return Err("WebP does not contain image data.".to_string());
    }
    let (width, height) = dimensions.ok_or_else(|| "WebP dimensions are missing.".to_string())?;
    validate_image_dimensions(width, height)?;
    Ok((width, height))
}

fn parse_bmp_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < 26 || &bytes[0..2] != b"BM" {
        return Err("BMP signature is invalid.".to_string());
    }
    let pixel_offset = le_u32(bytes, 10).ok_or_else(|| "BMP pixel offset is unreadable.".to_string())? as usize;
    let dib_size = le_u32(bytes, 14).ok_or_else(|| "BMP DIB header size is unreadable.".to_string())? as usize;
    if dib_size < 12 || 14 + dib_size > bytes.len() {
        return Err("BMP DIB header is invalid or truncated.".to_string());
    }
    if pixel_offset < 14 + dib_size || pixel_offset >= bytes.len() {
        return Err("BMP pixel data offset is invalid.".to_string());
    }
    let (width, height, bpp, compression, size_image): (u32, u32, u32, u32, usize) = if dib_size == 12 {
        let width = le_u16(bytes, 18).ok_or_else(|| "BMP width is unreadable.".to_string())? as u32;
        let height = le_u16(bytes, 20).ok_or_else(|| "BMP height is unreadable.".to_string())? as u32;
        let planes = le_u16(bytes, 22).ok_or_else(|| "BMP planes field is unreadable.".to_string())?;
        let bpp = le_u16(bytes, 24).ok_or_else(|| "BMP bit depth is unreadable.".to_string())? as u32;
        if planes != 1 {
            return Err("BMP plane count is invalid.".to_string());
        }
        (width, height, bpp, 0, 0)
    } else {
        let width_i = le_u32(bytes, 18).ok_or_else(|| "BMP width is unreadable.".to_string())? as i32;
        let height_i = le_u32(bytes, 22).ok_or_else(|| "BMP height is unreadable.".to_string())? as i32;
        if width_i <= 0 || height_i == 0 {
            return Err("BMP dimensions are invalid.".to_string());
        }
        let planes = le_u16(bytes, 26).ok_or_else(|| "BMP planes field is unreadable.".to_string())?;
        let bpp = le_u16(bytes, 28).ok_or_else(|| "BMP bit depth is unreadable.".to_string())? as u32;
        let compression = le_u32(bytes, 30).ok_or_else(|| "BMP compression field is unreadable.".to_string())?;
        let size_image = le_u32(bytes, 34).unwrap_or(0) as usize;
        if planes != 1 {
            return Err("BMP plane count is invalid.".to_string());
        }
        (width_i as u32, height_i.unsigned_abs(), bpp, compression, size_image)
    };
    validate_image_dimensions(width, height)?;
    let allowed_bpp = matches!(bpp, 1 | 2 | 4 | 8 | 16 | 24 | 32);
    if !allowed_bpp {
        return Err("BMP bit depth is unsupported.".to_string());
    }
    let compression_supported = match compression {
        0 => true,
        1 => bpp == 8,
        2 => bpp == 4,
        3 => bpp == 16 || bpp == 32,
        _ => false,
    };
    if !compression_supported {
        return Err("BMP compression type is unsupported.".to_string());
    }
    let row_stride = (((width as u64) * (bpp as u64) + 31) / 32) * 4;
    if compression == 0 {
        let needed = row_stride
            .checked_mul(height as u64)
            .ok_or_else(|| "BMP pixel data size overflows.".to_string())?;
        let available = (bytes.len() - pixel_offset) as u64;
        if needed > available {
            return Err("BMP pixel data is truncated.".to_string());
        }
    } else if size_image > 0 {
        let available = (bytes.len() - pixel_offset) as u64;
        if size_image as u64 > available {
            return Err("BMP compressed pixel data is truncated.".to_string());
        }
    }
    Ok((width, height))
}

fn decode_image_dimensions(
    bytes: &[u8],
    format: image::ImageFormat,
    label: &str,
) -> Result<(u32, u32), String> {
    match image::load_from_memory_with_format(bytes, format) {
        Ok(decoded) => {
            let width = decoded.width();
            let height = decoded.height();
            validate_image_dimensions(width, height)?;
            Ok((width, height))
        }
        Err(_) => Err(format!("{label} image data cannot be decoded.")),
    }
}

fn validate_image_bytes(bytes: Vec<u8>) -> Result<ValidatedImage, String> {
    if bytes.is_empty() {
        return Err("Image data is empty.".to_string());
    }
    if bytes.len() > FC_MAX_IMAGE_BYTES {
        return Err("Image exceeds the 10 MB single-image limit.".to_string());
    }
    let (mime_type, extension, dimensions) = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        (
            "image/png",
            "png",
            parse_png_dimensions(&bytes)?,
        )
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        parse_jpeg_dimensions(&bytes)?;
        (
            "image/jpeg",
            "jpg",
            decode_image_dimensions(&bytes, image::ImageFormat::Jpeg, "JPEG")?,
        )
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        parse_webp_dimensions(&bytes)?;
        (
            "image/webp",
            "webp",
            decode_image_dimensions(&bytes, image::ImageFormat::WebP, "WebP")?,
        )
    } else if bytes.starts_with(b"BM") {
        parse_bmp_dimensions(&bytes)?;
        (
            "image/bmp",
            "bmp",
            decode_image_dimensions(&bytes, image::ImageFormat::Bmp, "BMP")?,
        )
    } else {
        return Err("Unsupported image format. Only PNG, JPEG, WebP and BMP are accepted.".to_string());
    };
    validate_image_dimensions(dimensions.0, dimensions.1)?;
    let sha256 = sha256_hex(&bytes);
    Ok(ValidatedImage {
        bytes,
        mime_type: mime_type.to_string(),
        extension: extension.to_string(),
        width: dimensions.0,
        height: dimensions.1,
        sha256,
    })
}

fn extension_for_mime(mime_type: &str) -> Option<&'static str> {
    match trim_lower(mime_type).as_str() {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "image/bmp" | "image/x-ms-bmp" => Some("bmp"),
        _ => None,
    }
}

fn sanitize_file_name(input: &str, fallback_ext: &str) -> String {
    let base = input
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();
    let filtered: String = base
        .chars()
        .filter(|ch| {
            !ch.is_control()
                && !matches!(ch, ':' | '<' | '>' | '"' | '|' | '?' | '*')
        })
        .collect();
    let mut name = filtered.trim().trim_matches('.').to_string();
    if name.is_empty() {
        name = format!("screenshot.{fallback_ext}");
    }
    if char_count(&name) > 160 {
        name = truncate_chars(&name, 160);
    }
    if !name.contains('.') && !fallback_ext.is_empty() {
        name.push('.');
        name.push_str(fallback_ext);
    }
    name
}

fn sanitize_file_stem(input: &str) -> String {
    let filtered: String = input
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_control()
                || matches!(ch, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let cleaned = filtered.trim().trim_matches('.').trim();
    if cleaned.is_empty() {
        "template".to_string()
    } else {
        truncate_chars(cleaned, 80)
    }
}

// -- Template model ---------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcOverlayCalibration {
    pub image_points: Vec<[f64; 2]>,
    pub footprint_points: Vec<[f64; 2]>,
}

impl Default for FcOverlayCalibration {
    fn default() -> Self {
        Self {
            image_points: Vec::new(),
            footprint_points: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcOverlayState {
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    pub rotation_deg: f64,
    pub flip_x: bool,
    pub flip_y: bool,
    pub offset_x: f64,
    pub offset_y: f64,
    #[serde(default = "default_scale")]
    pub scale: f64,
    pub mm_per_px: f64,
    pub on_top: bool,
    pub calibration: FcOverlayCalibration,
}

impl Default for FcOverlayState {
    fn default() -> Self {
        Self {
            opacity: default_opacity(),
            rotation_deg: 0.0,
            flip_x: false,
            flip_y: false,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: default_scale(),
            mm_per_px: 0.0,
            on_top: false,
            calibration: FcOverlayCalibration::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcReferenceImage {
    pub id: String,
    pub file_name: String,
    pub stored_file: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
    pub added_at: u64,
    pub overlay_state: FcOverlayState,
}

impl Default for FcReferenceImage {
    fn default() -> Self {
        Self {
            id: String::new(),
            file_name: String::new(),
            stored_file: String::new(),
            mime_type: String::new(),
            size_bytes: 0,
            width: 0,
            height: 0,
            sha256: String::new(),
            added_at: 0,
            overlay_state: FcOverlayState::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcPointTarget {
    pub pin_numbers: Vec<String>,
    pub expected_x: Option<f64>,
    pub expected_y: Option<f64>,
    pub tolerance_x: Option<f64>,
    pub tolerance_y: Option<f64>,
    pub radial_tolerance: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcStandardRef {
    pub document: String,
    pub revision: String,
    pub version: String,
    pub section: String,
    pub page: String,
    pub date: String,
    pub notes: String,
}

impl FcStandardRef {
    fn is_empty(&self) -> bool {
        self.document.trim().is_empty()
            && self.revision.trim().is_empty()
            && self.version.trim().is_empty()
            && self.section.trim().is_empty()
            && self.page.trim().is_empty()
            && self.date.trim().is_empty()
            && self.notes.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcStandardRefs {
    pub datasheet: FcStandardRef,
    pub design_spec: FcStandardRef,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcPinRoleOverrides {
    pub exposed_pin_numbers: Vec<String>,
    pub mechanical_pin_numbers: Vec<String>,
    pub locating_hole_pin_numbers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcParameter {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub source: String,
    pub expected: Option<f64>,
    pub tolerance: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub expected_text: String,
    pub expected_bool: Option<bool>,
    pub datum: String,
    pub targets: Vec<FcPointTarget>,
    pub marker_selector: String,
    pub pin_numbers: Vec<String>,
    pub unit: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub notes: String,
}

impl Default for FcParameter {
    fn default() -> Self {
        Self {
            key: String::new(),
            label: String::new(),
            kind: FC_KIND_NUMERIC.to_string(),
            source: String::new(),
            expected: None,
            tolerance: None,
            min: None,
            max: None,
            expected_text: String::new(),
            expected_bool: None,
            datum: String::new(),
            targets: Vec::new(),
            marker_selector: String::new(),
            pin_numbers: Vec::new(),
            unit: String::new(),
            enabled: true,
            notes: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTemplate {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub footprint_name: String,
    pub description: String,
    pub mount_type: String,
    pub pin_count_expected: Option<u32>,
    #[serde(default)]
    pub exposed_pin_numbers: Vec<String>,
    #[serde(default)]
    pub pin_role_overrides: FcPinRoleOverrides,
    #[serde(default)]
    pub standard_refs: FcStandardRefs,
    #[serde(default = "default_unit")]
    pub unit: String,
    pub parameters: Vec<FcParameter>,
    pub reference_images: Vec<FcReferenceImage>,
    pub created_at: u64,
    pub updated_at: u64,
}

impl Default for FcTemplate {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            id: String::new(),
            name: String::new(),
            footprint_name: String::new(),
            description: String::new(),
            mount_type: String::new(),
            pin_count_expected: None,
            exposed_pin_numbers: Vec::new(),
            pin_role_overrides: FcPinRoleOverrides::default(),
            standard_refs: FcStandardRefs::default(),
            unit: default_unit(),
            parameters: Vec::new(),
            reference_images: Vec::new(),
            created_at: 0,
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTemplateSummary {
    pub id: String,
    pub name: String,
    pub footprint_name: String,
    pub description: String,
    pub mount_type: String,
    pub pin_count_expected: Option<u32>,
    pub unit: String,
    pub parameter_count: usize,
    pub enabled_parameter_count: usize,
    pub reference_image_count: usize,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTemplateIndex {
    pub schema_version: u32,
    pub templates: Vec<FcTemplateSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcPendingImage {
    pub id: String,
    pub file_name: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTemplateSaveResult {
    pub template: FcTemplate,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcDeleteTemplateResult {
    pub deleted: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTemplateImagePayload {
    pub image_id: String,
    pub mime_type: String,
    pub data_base64: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcEmbeddedImageExport {
    pub id: String,
    pub file_name: String,
    pub mime_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTemplateExportDoc {
    pub format: String,
    pub format_version: u32,
    pub exported_at: u64,
    pub include_images: bool,
    pub template: FcTemplate,
    pub embedded_images: Vec<FcEmbeddedImageExport>,
}

impl Default for FcTemplateExportDoc {
    fn default() -> Self {
        Self {
            format: FC_EXPORT_FORMAT.to_string(),
            format_version: FC_EXPORT_FORMAT_VERSION,
            exported_at: 0,
            include_images: false,
            template: FcTemplate::default(),
            embedded_images: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTemplateExportResult {
    pub suggested_file_name: String,
    pub content: String,
    pub include_images: bool,
    pub image_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcImportTemplateResult {
    pub template: FcTemplate,
    pub warnings: Vec<String>,
    pub images_imported: usize,
    pub images_skipped: usize,
}

// -- Template and image validation ------------------------------------------

fn validate_template_id(id: &str) -> CommandResult<()> {
    let valid = !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    if valid {
        Ok(())
    } else {
        Err(fc_error(
            "FC_TEMPLATE_ID_INVALID",
            "Footprint Check template id is invalid.",
            id.to_string(),
        ))
    }
}

fn validate_image_id(id: &str) -> CommandResult<()> {
    let valid = !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    if valid {
        Ok(())
    } else {
        Err(fc_error(
            "FC_IMAGE_ID_INVALID",
            "Footprint Check reference image id is invalid.",
            id.to_string(),
        ))
    }
}

fn canonical_stored_file(template_id: &str, image_id: &str, extension: &str) -> String {
    format!("images/{template_id}/{image_id}.{extension}")
}

fn validate_calibration_points(points: &[[f64; 2]], field: &str) -> CommandResult<()> {
    if points.is_empty() {
        return Ok(());
    }
    if points.len() != 2 {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check overlay calibration requires two image points and two footprint points.",
            format!("{field} contains {} point(s).", points.len()),
        ));
    }
    for point in points {
        if !point[0].is_finite()
            || !point[1].is_finite()
            || point[0].abs() > 1.0e7
            || point[1].abs() > 1.0e7
        {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check overlay calibration coordinates are invalid.",
                field.to_string(),
            ));
        }
    }
    Ok(())
}

fn normalize_overlay_state(state: &mut FcOverlayState) -> CommandResult<()> {
    if !state.opacity.is_finite() || state.opacity < 0.0 || state.opacity > 1.0 {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check overlay opacity must be between 0 and 1.",
            state.opacity.to_string(),
        ));
    }
    if !state.rotation_deg.is_finite() || state.rotation_deg.abs() > 36000.0 {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check overlay rotation is invalid.",
            state.rotation_deg.to_string(),
        ));
    }
    if !state.offset_x.is_finite()
        || !state.offset_y.is_finite()
        || state.offset_x.abs() > 1.0e6
        || state.offset_y.abs() > 1.0e6
    {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check overlay offset is invalid.",
            format!("offsetX={}, offsetY={}", state.offset_x, state.offset_y),
        ));
    }
    if !state.scale.is_finite() || state.scale <= 0.0 || state.scale > 1000.0 {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check overlay scale is invalid.",
            state.scale.to_string(),
        ));
    }
    if !state.mm_per_px.is_finite() || state.mm_per_px < 0.0 || state.mm_per_px > 1.0e6 {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check overlay calibration scale is invalid.",
            state.mm_per_px.to_string(),
        ));
    }
    validate_calibration_points(&state.calibration.image_points, "calibration.imagePoints")?;
    validate_calibration_points(&state.calibration.footprint_points, "calibration.footprintPoints")?;
    Ok(())
}

fn validate_parameter_number(
    value: Option<f64>,
    label: &str,
    allow_negative: bool,
) -> CommandResult<()> {
    if let Some(number) = value {
        if !number.is_finite() || number.abs() > 1.0e12 || (!allow_negative && number < 0.0) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check template parameter value is invalid.",
                format!("{label}={number}"),
            ));
        }
    }
    Ok(())
}

fn validate_reference_image_limits(images: &[FcReferenceImage]) -> CommandResult<()> {
    if images.len() > FC_MAX_IMAGES {
        return Err(fc_error(
            "FC_IMAGE_COUNT_LIMIT",
            "A Footprint Check template can contain at most 8 reference images.",
            format!("Found {} images.", images.len()),
        ));
    }
    let mut total = 0u64;
    for image in images {
        if image.size_bytes == 0 || image.size_bytes > FC_MAX_IMAGE_BYTES as u64 {
            return Err(fc_error(
                "FC_IMAGE_SINGLE_TOO_LARGE",
                "Reference image size is outside the 10 MB limit.",
                format!("{}: {} bytes", image.file_name, image.size_bytes),
            ));
        }
        total = total
            .checked_add(image.size_bytes)
            .ok_or_else(|| {
                fc_error(
                    "FC_IMAGE_TOTAL_TOO_LARGE",
                    "Total reference image size overflows.",
                    image.file_name.clone(),
                )
            })?;
    }
    if total > FC_MAX_TOTAL_IMAGE_BYTES as u64 {
        return Err(fc_error(
            "FC_IMAGE_TOTAL_TOO_LARGE",
            "Total reference image size exceeds the 20 MB per-template limit.",
            format!("Total {total} bytes."),
        ));
    }
    Ok(())
}

fn parse_bool_text(value: &str) -> Option<bool> {
    match trim_lower(value).as_str() {
        "true" | "yes" | "1" | "pass" | "present" => Some(true),
        "false" | "no" | "0" | "fail" | "absent" => Some(false),
        _ => None,
    }
}

fn normalize_role_pin_list(raw: &[String], field: &str) -> CommandResult<Vec<String>> {
    let mut normalized: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw_pin in raw {
        let pin = raw_pin.trim().to_string();
        if pin.is_empty() {
            continue;
        }
        if char_count(&pin) > FC_MAX_ROLE_PIN_CHARS {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check role pin selector is too long.",
                format!("{field}: {pin}"),
            ));
        }
        if normalized.len() >= FC_MAX_ROLE_PIN_ENTRIES {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check role pin list is too long.",
                format!("{field}: limit is {FC_MAX_ROLE_PIN_ENTRIES} entries."),
            ));
        }
        if seen.insert(pin.to_ascii_uppercase()) {
            normalized.push(pin);
        }
    }
    Ok(normalized)
}

fn normalize_standard_ref(reference: &mut FcStandardRef, label: &str) -> CommandResult<()> {
    for (field, value) in [
        ("document", &mut reference.document),
        ("revision", &mut reference.revision),
        ("version", &mut reference.version),
        ("section", &mut reference.section),
        ("page", &mut reference.page),
        ("date", &mut reference.date),
        ("notes", &mut reference.notes),
    ] {
        *value = value.trim().to_string();
        if char_count(value) > FC_MAX_STANDARD_REF_CHARS {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check standard reference field is too long.",
                format!("{label}.{field}"),
            ));
        }
    }
    Ok(())
}

fn format_angle_token(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 1e-6 {
        format!("{}", rounded.round() as i64)
    } else {
        let mut text = format!("{rounded:.1}");
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        text
    }
}

fn normalize_marker_type_tokens(value: &str) -> CommandResult<String> {
    let mut tokens: Vec<String> = Vec::new();
    for raw in split_tokens(value) {
        let canonical = match raw.to_ascii_lowercase().as_str() {
            "dot" | "circle" | "round" => "circle",
            "marker" | "line" | "mark" | "triangle" | "tri" | "custom" => "marker",
            "other" => "other",
            _ => {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check pin 1 marker type is invalid.",
                    raw,
                ))
            }
        };
        if !tokens.iter().any(|item| item == canonical) {
            tokens.push(canonical.to_string());
        }
    }
    tokens.sort();
    Ok(tokens.join(","))
}

fn normalize_refdes_placement_tokens(value: &str) -> CommandResult<String> {
    let mut tokens: Vec<String> = Vec::new();
    for raw in split_tokens(value) {
        let canonical = match raw.to_ascii_lowercase().as_str() {
            "inside" | "inside_place_bound" | "inside_placebound" | "within" => "inside",
            "outside" | "outside_place_bound" | "outside_placebound" => "outside",
            _ => {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check refdes placement expectation is invalid.",
                    raw,
                ))
            }
        };
        if !tokens.iter().any(|item| item == canonical) {
            tokens.push(canonical.to_string());
        }
    }
    tokens.sort();
    Ok(tokens.join(","))
}

fn normalize_refdes_rotation_tokens(value: &str) -> CommandResult<String> {
    let mut values: Vec<f64> = Vec::new();
    for raw in split_tokens(value) {
        let parsed = raw.parse::<f64>().map_err(|_| {
            fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check refdes rotation expectation must be numeric degrees.",
                raw.clone(),
            )
        })?;
        if !parsed.is_finite() || !(0.0..=360.0).contains(&parsed) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check refdes rotation expectation is out of range.",
                raw,
            ));
        }
        let normalized = normalize_angle(parsed);
        if !values.iter().any(|existing| (*existing - normalized).abs() < 0.05) {
            values.push(normalized);
        }
    }
    values.sort_by(|a, b| a.total_cmp(b));
    Ok(values
        .into_iter()
        .map(format_angle_token)
        .collect::<Vec<_>>()
        .join(","))
}

fn normalize_origin_convention_tokens(value: &str) -> CommandResult<String> {
    let mut tokens: Vec<String> = Vec::new();
    for raw in split_tokens(value) {
        let token = raw.to_ascii_lowercase();
        if !is_allowed_origin_convention(&token) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check origin convention is invalid.",
                raw,
            ));
        }
        if !tokens.iter().any(|item| item == &token) {
            tokens.push(token);
        }
    }
    tokens.sort();
    Ok(tokens.join(","))
}

fn validate_datum_value(datum: &str) -> CommandResult<()> {
    if matches!(
        datum,
        "origin"
            | "body_center"
            | "place_bound_center"
            | "assembly_center"
            | "pin1"
            | "pad_array_center"
    ) {
        return Ok(());
    }
    if let Some(pin) = datum.strip_prefix("pin:") {
        if !pin.trim().is_empty() {
            return Ok(());
        }
    }
    Err(fc_error(
        "FC_TEMPLATE_INVALID",
        "Footprint Check datum is invalid.",
        datum.to_string(),
    ))
}

fn normalize_point_targets(
    parameter: &mut FcParameter,
    key: &str,
    enabled: bool,
) -> CommandResult<()> {
    if parameter.targets.len() > FC_MAX_POINT_TARGETS {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check point parameter contains too many targets.",
            format!("{key}: limit is {FC_MAX_POINT_TARGETS}."),
        ));
    }
    let mut normalized_targets: Vec<FcPointTarget> = Vec::new();
    for mut target in std::mem::take(&mut parameter.targets) {
        target.pin_numbers = normalize_role_pin_list(&target.pin_numbers, key)?;
        for value in [
            target.expected_x,
            target.expected_y,
            target.tolerance_x,
            target.tolerance_y,
            target.radial_tolerance,
        ] {
            if let Some(number) = value {
                if !number.is_finite() || number.abs() > 1.0e12 {
                    return Err(fc_error(
                        "FC_TEMPLATE_INVALID",
                        "Footprint Check point target contains an invalid number.",
                        key.to_string(),
                    ));
                }
            }
        }
        for tolerance in [
            target.tolerance_x,
            target.tolerance_y,
            target.radial_tolerance,
        ]
        .into_iter()
        .flatten()
        {
            if tolerance < 0.0 {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check point target tolerance cannot be negative.",
                    key.to_string(),
                ));
            }
        }
        normalized_targets.push(target);
    }
    parameter.targets = normalized_targets;
    if enabled {
        if parameter.datum.is_empty() {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check point parameter requires an explicit datum.",
                key.to_string(),
            ));
        }
        if key != "pin1MarkerPosition" && parameter.targets.is_empty() {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check position parameter requires at least one target.",
                key.to_string(),
            ));
        }
        for target in &parameter.targets {
            if target.expected_x.is_none() || target.expected_y.is_none() {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check point target requires expectedX and expectedY.",
                    key.to_string(),
                ));
            }
            if target.tolerance_x.is_none()
                && target.tolerance_y.is_none()
                && target.radial_tolerance.is_none()
            {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check point target requires a tolerance.",
                    key.to_string(),
                ));
            }
            if matches!(key, "locatingHolePosition" | "mechanicalPinPosition")
                && target.pin_numbers.is_empty()
            {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check position target requires pinNumbers.",
                    key.to_string(),
                ));
            }
        }
    }
    Ok(())
}

fn normalize_validate_template(template: &mut FcTemplate) -> CommandResult<()> {
    if template.schema_version == FC_LEGACY_TEMPLATE_SCHEMA_VERSION {
        template.schema_version = FC_TEMPLATE_SCHEMA_VERSION;
    } else if template.schema_version != FC_TEMPLATE_SCHEMA_VERSION {
        return Err(fc_error(
            "FC_TEMPLATE_SCHEMA_UNSUPPORTED",
            "Footprint Check template uses an unsupported schema version.",
            format!(
                "Found schemaVersion {}, expected {} (legacy {} is migrated).",
                template.schema_version, FC_TEMPLATE_SCHEMA_VERSION, FC_LEGACY_TEMPLATE_SCHEMA_VERSION
            ),
        ));
    }
    validate_template_id(&template.id)?;
    template.name = template.name.trim().to_string();
    template.footprint_name = template.footprint_name.trim().to_string();
    template.description = template.description.trim().to_string();
    template.mount_type = trim_upper(&template.mount_type);
    template.unit = template.unit.trim().to_ascii_lowercase();
    if template.unit.is_empty() {
        template.unit = "mm".to_string();
    }
    if template.name.is_empty() {
        return Err(fc_error(
            "FC_TEMPLATE_NAME_REQUIRED",
            "Footprint Check template name is required.",
            String::new(),
        ));
    }
    if char_count(&template.name) > FC_MAX_TEMPLATE_NAME_CHARS {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check template name is too long.",
            format!("Limit is {} characters.", FC_MAX_TEMPLATE_NAME_CHARS),
        ));
    }
    if template.footprint_name.is_empty() {
        return Err(fc_error(
            "FC_TEMPLATE_FOOTPRINT_REQUIRED",
            "Footprint Check template footprint name is required.",
            String::new(),
        ));
    }
    if char_count(&template.footprint_name) > FC_MAX_FOOTPRINT_NAME_CHARS {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check template footprint name is too long.",
            format!("Limit is {} characters.", FC_MAX_FOOTPRINT_NAME_CHARS),
        ));
    }
    if char_count(&template.description) > FC_MAX_DESCRIPTION_CHARS {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check template description is too long.",
            format!("Limit is {} characters.", FC_MAX_DESCRIPTION_CHARS),
        ));
    }
    if !matches!(template.mount_type.as_str(), "" | "SMD" | "PTH" | "MIX") {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check template mount type must be SMD, PTH or MIX.",
            template.mount_type.clone(),
        ));
    }
    if !matches!(template.unit.as_str(), "mm" | "mil") {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check template unit must be mm or mil.",
            template.unit.clone(),
        ));
    }
    normalize_standard_ref(&mut template.standard_refs.datasheet, "datasheet")?;
    normalize_standard_ref(&mut template.standard_refs.design_spec, "designSpec")?;

    if template.pin_role_overrides.exposed_pin_numbers.is_empty()
        && !template.exposed_pin_numbers.is_empty()
    {
        template.pin_role_overrides.exposed_pin_numbers =
            template.exposed_pin_numbers.clone();
    }
    template.pin_role_overrides.exposed_pin_numbers =
        normalize_role_pin_list(&template.pin_role_overrides.exposed_pin_numbers, "exposedPinNumbers")?;
    template.pin_role_overrides.mechanical_pin_numbers = normalize_role_pin_list(
        &template.pin_role_overrides.mechanical_pin_numbers,
        "mechanicalPinNumbers",
    )?;
    template.pin_role_overrides.locating_hole_pin_numbers = normalize_role_pin_list(
        &template.pin_role_overrides.locating_hole_pin_numbers,
        "locatingHolePinNumbers",
    )?;
    {
        let exposed: HashSet<String> = template
            .pin_role_overrides
            .exposed_pin_numbers
            .iter()
            .map(|pin| pin.to_ascii_uppercase())
            .collect();
        let mechanical: HashSet<String> = template
            .pin_role_overrides
            .mechanical_pin_numbers
            .iter()
            .map(|pin| pin.to_ascii_uppercase())
            .collect();
        let locating: HashSet<String> = template
            .pin_role_overrides
            .locating_hole_pin_numbers
            .iter()
            .map(|pin| pin.to_ascii_uppercase())
            .collect();
        for pin in exposed.intersection(&mechanical) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check pin role overrides conflict.",
                format!("{pin} is listed as both exposed and mechanical."),
            ));
        }
        for pin in exposed.intersection(&locating) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check pin role overrides conflict.",
                format!("{pin} is listed as both exposed and locating hole."),
            ));
        }
        for pin in mechanical.intersection(&locating) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check pin role overrides conflict.",
                format!("{pin} is listed as both mechanical and locating hole."),
            ));
        }
    }
    template.exposed_pin_numbers = template.pin_role_overrides.exposed_pin_numbers.clone();

    if template.parameters.len() > FC_MAX_PARAMS {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check template contains too many parameters.",
            format!("Limit is {FC_MAX_PARAMS}."),
        ));
    }
    let mut seen_param_keys: HashSet<String> = HashSet::new();
    let mut shared_marker_selector: Option<String> = None;
    for parameter in &mut template.parameters {
        parameter.key = parameter.key.trim().to_string();
        if parameter.key.is_empty()
            || parameter.key.len() > 64
            || !parameter
                .key
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check template parameter key is invalid.",
                parameter.key.clone(),
            ));
        }
        let lower_key = parameter.key.to_ascii_lowercase();
        if !seen_param_keys.insert(lower_key) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check template parameter keys must be unique.",
                parameter.key.clone(),
            ));
        }
        let meta = builtin_param_meta(&parameter.key);
        if meta.is_none() && matches!(parameter.key.as_str(), "pinCount" | "mountType") {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "pinCount and mountType are top-level template fields, not parameter rows.",
                parameter.key.clone(),
            ));
        }
        if meta.is_none() && parameter.key.starts_with("builtin_") {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Custom parameter key uses a reserved prefix.",
                parameter.key.clone(),
            ));
        }
        let custom_label_missing = meta.is_none() && parameter.label.trim().is_empty();
        parameter.label = parameter.label.trim().to_string();
        if parameter.label.is_empty() {
            parameter.label = parameter.key.clone();
        }
        if char_count(&parameter.label) > FC_MAX_LABEL_CHARS {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check template parameter label is too long.",
                parameter.key.clone(),
            ));
        }
        parameter.notes = parameter.notes.trim().to_string();
        if char_count(&parameter.notes) > FC_MAX_NOTES_CHARS {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check template parameter notes are too long.",
                parameter.key.clone(),
            ));
        }
        if custom_label_missing {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Custom Footprint Check parameters require a display label.",
                parameter.key.clone(),
            ));
        }
        parameter.pin_numbers = normalize_role_pin_list(&parameter.pin_numbers, &parameter.key)?;

        let source_raw = trim_lower(&parameter.source);
        let resolved_source = if source_raw.is_empty() {
            meta.map(|item| item.source)
                .unwrap_or(FC_SOURCE_DATASHEET)
                .to_string()
        } else if source_raw == FC_SOURCE_DATASHEET || source_raw == FC_SOURCE_DESIGN_SPEC {
            source_raw
        } else {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check parameter source must be datasheet or design_spec.",
                format!("{}: {}", parameter.key, parameter.source),
            ));
        };
        if let Some(meta) = meta {
            if resolved_source != meta.source {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check parameter source does not match its standard basis.",
                    format!("{} must use source {}.", parameter.key, meta.source),
                ));
            }
            parameter.kind = meta.kind.to_string();
        } else {
            let kind = trim_lower(&parameter.kind);
            let kind = if kind.is_empty() {
                FC_KIND_NUMERIC.to_string()
            } else {
                kind
            };
            if !matches!(
                kind.as_str(),
                FC_KIND_NUMERIC
                    | FC_KIND_ENUM
                    | FC_KIND_BOOLEAN
                    | FC_KIND_TEXT
                    | FC_KIND_POINT
                    | FC_KIND_MODEL3D
            ) {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check parameter kind is unsupported.",
                    format!("{}: {}", parameter.key, parameter.kind),
                ));
            }
            if kind != FC_KIND_NUMERIC {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Custom Footprint Check parameters support numeric kind only.",
                    format!("{}: {kind}", parameter.key),
                ));
            }
            parameter.kind = kind;
        }
        parameter.source = resolved_source;

        match parameter.kind.as_str() {
            FC_KIND_NUMERIC => {
                parameter.unit = if parameter.key == "model3dRotation" {
                    "deg".to_string()
                } else if is_count_or_scale_key(&parameter.key) {
                    String::new()
                } else {
                    template.unit.clone()
                };
                parameter.expected_text.clear();
                parameter.expected_bool = None;
                parameter.targets.clear();
                if !is_origin_offset_key(&parameter.key) {
                    parameter.datum.clear();
                } else {
                    parameter.datum = trim_lower(&parameter.datum);
                    if !parameter.datum.is_empty() {
                        validate_datum_value(&parameter.datum)?;
                    }
                }
                validate_parameter_number(parameter.expected, "expected", true)?;
                validate_parameter_number(parameter.tolerance, "tolerance", false)?;
                validate_parameter_number(parameter.min, "min", true)?;
                validate_parameter_number(parameter.max, "max", true)?;
                if let (Some(min), Some(max)) = (parameter.min, parameter.max) {
                    if min > max {
                        return Err(fc_error(
                            "FC_TEMPLATE_INVALID",
                            "Footprint Check template parameter minimum cannot exceed maximum.",
                            parameter.key.clone(),
                        ));
                    }
                }
                if parameter.unit.len() > FC_MAX_UNIT_CHARS {
                    return Err(fc_error(
                        "FC_TEMPLATE_INVALID",
                        "Footprint Check template parameter unit is too long.",
                        parameter.key.clone(),
                    ));
                }
            }
            FC_KIND_ENUM => {
                parameter.unit.clear();
                parameter.expected = None;
                parameter.min = None;
                parameter.max = None;
                parameter.expected_bool = None;
                parameter.targets.clear();
                parameter.datum.clear();
                parameter.expected_text = parameter.expected_text.trim().to_string();
                if char_count(&parameter.expected_text) > 200 {
                    return Err(fc_error(
                        "FC_TEMPLATE_INVALID",
                        "Footprint Check enum expectation is too long.",
                        parameter.key.clone(),
                    ));
                }
                match parameter.key.as_str() {
                    "originConvention" => {
                        validate_parameter_number(parameter.tolerance, "tolerance", false)?;
                        parameter.expected_text =
                            normalize_origin_convention_tokens(&parameter.expected_text)?;
                    }
                    "pin1MarkerType" => {
                        parameter.tolerance = None;
                        parameter.expected_text =
                            normalize_marker_type_tokens(&parameter.expected_text)?;
                    }
                    "refdesPlacement" => {
                        parameter.tolerance = None;
                        parameter.expected_text =
                            normalize_refdes_placement_tokens(&parameter.expected_text)?;
                    }
                    "refdesRotation" => {
                        parameter.tolerance = None;
                        parameter.expected_text =
                            normalize_refdes_rotation_tokens(&parameter.expected_text)?;
                    }
                    _ => {
                        parameter.tolerance = None;
                    }
                }
            }
            FC_KIND_BOOLEAN => {
                parameter.unit.clear();
                parameter.expected = None;
                parameter.tolerance = None;
                parameter.min = None;
                parameter.max = None;
                parameter.datum.clear();
                parameter.targets.clear();
                if parameter.expected_bool.is_none() {
                    if let Some(parsed) = parse_bool_text(&parameter.expected_text) {
                        parameter.expected_bool = Some(parsed);
                    }
                }
                if parameter.expected_bool.is_none() {
                    return Err(fc_error(
                        "FC_TEMPLATE_INVALID",
                        "Footprint Check boolean parameter requires expectedBool.",
                        parameter.key.clone(),
                    ));
                }
                parameter.expected_text.clear();
            }
            FC_KIND_TEXT => {
                parameter.unit.clear();
                parameter.expected = None;
                parameter.tolerance = None;
                parameter.min = None;
                parameter.max = None;
                parameter.expected_bool = None;
                parameter.datum.clear();
                parameter.targets.clear();
                parameter.expected_text = parameter.expected_text.trim().to_string();
                if char_count(&parameter.expected_text) > 2000 {
                    return Err(fc_error(
                        "FC_TEMPLATE_INVALID",
                        "Footprint Check text expectation is too long.",
                        parameter.key.clone(),
                    ));
                }
            }
            FC_KIND_POINT => {
                parameter.unit = template.unit.clone();
                parameter.expected = None;
                parameter.tolerance = None;
                parameter.min = None;
                parameter.max = None;
                parameter.expected_text.clear();
                parameter.expected_bool = None;
                parameter.datum = trim_lower(&parameter.datum);
                if !parameter.datum.is_empty() {
                    validate_datum_value(&parameter.datum)?;
                }
                let point_key = parameter.key.clone();
                let point_enabled = parameter.enabled;
                normalize_point_targets(parameter, &point_key, point_enabled)?;
            }
            FC_KIND_MODEL3D => {
                parameter.unit.clear();
                parameter.expected = None;
                parameter.tolerance = None;
                parameter.min = None;
                parameter.max = None;
                parameter.datum.clear();
                parameter.targets.clear();
                if parameter.expected_bool.is_none() {
                    if let Some(parsed) = parse_bool_text(&parameter.expected_text) {
                        parameter.expected_bool = Some(parsed);
                    }
                }
                if parameter.expected_bool.is_none() {
                    return Err(fc_error(
                        "FC_TEMPLATE_INVALID",
                        "Footprint Check 3D model parameter requires expectedBool.",
                        parameter.key.clone(),
                    ));
                }
                parameter.expected_text.clear();
            }
            _ => {}
        }
        parameter.marker_selector = parameter.marker_selector.trim().to_string();
        if !parameter.marker_selector.is_empty() {
            if !parameter.key.starts_with("pin1Marker") {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check markerSelector is only valid for Pin 1 marker rules.",
                    parameter.key.clone(),
                ));
            }
            if char_count(&parameter.marker_selector) > 300 {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check markerSelector is too long.",
                    parameter.key.clone(),
                ));
            }
            if let Err(detail) = parse_marker_selector(&parameter.marker_selector) {
                return Err(fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check markerSelector is invalid.",
                    format!("{}: {detail}", parameter.key),
                ));
            }
            if let Some(existing) = &shared_marker_selector {
                if existing != &parameter.marker_selector {
                    return Err(fc_error(
                        "FC_TEMPLATE_INVALID",
                        "Pin 1 marker rules must use the same markerSelector.",
                        parameter.key.clone(),
                    ));
                }
            } else {
                shared_marker_selector = Some(parameter.marker_selector.clone());
            }
        }
    }

    if template.reference_images.len() > FC_MAX_IMAGES {
        return Err(fc_error(
            "FC_IMAGE_COUNT_LIMIT",
            "A Footprint Check template can contain at most 8 reference images.",
            format!("Found {} images.", template.reference_images.len()),
        ));
    }
    let mut seen_image_ids: HashSet<String> = HashSet::new();
    for image in &mut template.reference_images {
        validate_image_id(&image.id)?;
        if !seen_image_ids.insert(image.id.clone()) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image ids must be unique.",
                image.id.clone(),
            ));
        }
        image.mime_type = trim_lower(&image.mime_type);
        let extension = extension_for_mime(&image.mime_type).ok_or_else(|| {
            fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image type is unsupported.",
                format!("{}: {}", image.id, image.mime_type),
            )
        })?;
        let expected_stored = canonical_stored_file(&template.id, &image.id, extension);
        if image.stored_file.trim() != expected_stored {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image storedFile path is invalid.",
                format!("Expected '{}'.", expected_stored),
            ));
        }
        image.stored_file = expected_stored;
        image.file_name = sanitize_file_name(&image.file_name, extension);
        if char_count(&image.file_name) > 160 {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image file name is too long.",
                image.id.clone(),
            ));
        }
        validate_image_dimensions(image.width, image.height).map_err(|detail| {
            fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image dimensions are invalid.",
                detail,
            )
        })?;
        if image.size_bytes == 0 || image.size_bytes > FC_MAX_IMAGE_BYTES as u64 {
            return Err(fc_error(
                "FC_IMAGE_SINGLE_TOO_LARGE",
                "Reference image size is outside the 10 MB limit.",
                format!("{}: {} bytes", image.id, image.size_bytes),
            ));
        }
        image.sha256 = trim_lower(&image.sha256);
        let valid_hash = image.sha256.len() == 64
            && image.sha256.chars().all(|ch| ch.is_ascii_hexdigit());
        if !valid_hash {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image sha256 is invalid.",
                image.id.clone(),
            ));
        }
        normalize_overlay_state(&mut image.overlay_state)?;
    }
    validate_reference_image_limits(&template.reference_images)?;
    Ok(())
}

// -- Template persistence ---------------------------------------------------

pub(crate) fn template_dir(app: &AppHandle) -> CommandResult<PathBuf> {
    Ok(portable::app_data_dir(app)?
        .join("templates")
        .join("footprint-check"))
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("index.json")
}

fn template_file_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

fn template_images_dir(dir: &Path, template_id: &str) -> PathBuf {
    dir.join("images").join(template_id)
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("file")
        .to_string();
    name.push_str(".bak");
    path.with_file_name(name)
}

fn write_bytes_atomic_with_backup(path: &Path, bytes: &[u8]) -> CommandResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            fc_error(
                "FC_DIR_CREATE_FAILED",
                "Failed to create the Footprint Check template directory.",
                format!("{}: {error}", parent.display()),
            )
        })?;
    }
    let file_name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("file");
    let tmp_path = path.with_file_name(format!(".{file_name}.{}.tmp", Uuid::new_v4()));
    fs::write(&tmp_path, bytes).map_err(|error| {
        fc_error(
            "FC_WRITE_FAILED",
            "Failed to write the Footprint Check file.",
            format!("{}: {error}", tmp_path.display()),
        )
    })?;
    let had_existing = path.exists();
    if had_existing {
        let bak = backup_path(path);
        let _ = fs::remove_file(&bak);
        if let Err(error) = fs::rename(path, &bak) {
            let _ = fs::remove_file(&tmp_path);
            return Err(fc_error(
                "FC_BACKUP_FAILED",
                "Failed to back up the previous Footprint Check file.",
                format!("{}: {error}", bak.display()),
            ));
        }
    }
    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        if had_existing {
            let _ = fs::rename(backup_path(path), path);
        }
        return Err(fc_error(
            "FC_WRITE_FAILED",
            "Failed to finalize the Footprint Check file.",
            format!("{}: {error}", path.display()),
        ));
    }
    Ok(())
}

fn write_new_bytes_atomic(path: &Path, bytes: &[u8]) -> CommandResult<()> {
    if path.exists() {
        return Err(fc_error(
            "FC_WRITE_FAILED",
            "Refusing to overwrite an existing Footprint Check image copy.",
            format!("{} already exists.", path.display()),
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            fc_error(
                "FC_DIR_CREATE_FAILED",
                "Failed to create the Footprint Check image directory.",
                format!("{}: {error}", parent.display()),
            )
        })?;
    }
    let file_name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("image");
    let tmp_path = path.with_file_name(format!(".{file_name}.{}.tmp", Uuid::new_v4()));
    fs::write(&tmp_path, bytes).map_err(|error| {
        let _ = fs::remove_file(&tmp_path);
        fc_error(
            "FC_WRITE_FAILED",
            "Failed to write the Footprint Check image copy.",
            format!("{}: {error}", tmp_path.display()),
        )
    })?;
    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(fc_error(
            "FC_WRITE_FAILED",
            "Failed to finalize the Footprint Check image copy.",
            format!("{}: {error}", path.display()),
        ));
    }
    Ok(())
}

fn write_json_file<T: Serialize>(path: &Path, value: &T) -> CommandResult<()> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| {
        fc_error(
            "FC_SERIALIZE_FAILED",
            "Failed to serialize Footprint Check data.",
            error.to_string(),
        )
    })?;
    bytes.push(b'\n');
    write_bytes_atomic_with_backup(path, &bytes)
}

fn read_json_file<T: DeserializeOwned>(path: &Path) -> CommandResult<T> {
    let bytes = fs::read(path).map_err(|error| {
        fc_error(
            "FC_READ_FAILED",
            "Failed to read a Footprint Check file.",
            format!("{}: {error}", path.display()),
        )
    })?;
    serde_json::from_slice(&bytes).map_err(|error| {
        fc_error(
            "FC_PARSE_FAILED",
            "Failed to parse a Footprint Check file.",
            format!("{}: {error}", path.display()),
        )
    })
}

fn summary_of(template: &FcTemplate) -> FcTemplateSummary {
    FcTemplateSummary {
        id: template.id.clone(),
        name: template.name.clone(),
        footprint_name: template.footprint_name.clone(),
        description: template.description.clone(),
        mount_type: template.mount_type.clone(),
        pin_count_expected: template.pin_count_expected,
        unit: template.unit.clone(),
        parameter_count: template.parameters.len(),
        enabled_parameter_count: template
            .parameters
            .iter()
            .filter(|parameter| parameter.enabled)
            .count(),
        reference_image_count: template.reference_images.len(),
        created_at: template.created_at,
        updated_at: template.updated_at,
    }
}

fn sort_summaries(summaries: &mut [FcTemplateSummary]) {
    summaries.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn read_template_file(path: &Path, expected_id: &str) -> CommandResult<FcTemplate> {
    let mut template: FcTemplate = read_json_file(path)?;
    if template.id.trim().is_empty() {
        template.id = expected_id.to_string();
    }
    if template.id != expected_id {
        return Err(fc_error(
            "FC_TEMPLATE_ID_MISMATCH",
            "Footprint Check template file id does not match its file name.",
            format!("{} contains id '{}'", path.display(), template.id),
        ));
    }
    normalize_validate_template(&mut template)?;
    Ok(template)
}

fn validate_index(index: &mut FcTemplateIndex) -> CommandResult<()> {
    if index.schema_version != FC_INDEX_SCHEMA_VERSION {
        return Err(fc_error(
            "FC_INDEX_VERSION_UNSUPPORTED",
            "Footprint Check template index uses an unsupported schema version.",
            format!(
                "Found schemaVersion {}, expected {}.",
                index.schema_version, FC_INDEX_SCHEMA_VERSION
            ),
        ));
    }
    for summary in &index.templates {
        validate_template_id(&summary.id)?;
    }
    Ok(())
}

fn restore_missing_templates(dir: &Path, index: &FcTemplateIndex) -> bool {
    let mut restored = false;
    for summary in &index.templates {
        let path = template_file_path(dir, &summary.id);
        if path.is_file() {
            continue;
        }
        let bak = backup_path(&path);
        if bak.is_file() && fs::rename(&bak, &path).is_ok() {
            restored = true;
        }
    }
    restored
}

fn rebuild_index(dir: &Path) -> CommandResult<FcTemplateIndex> {
    let mut summaries = Vec::new();
    let entries = fs::read_dir(dir).map_err(|error| {
        fc_error(
            "FC_DIR_READ_FAILED",
            "Failed to read the Footprint Check template directory.",
            format!("{}: {error}", dir.display()),
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            fc_error(
                "FC_DIR_READ_FAILED",
                "Failed to read the Footprint Check template directory.",
                error.to_string(),
            )
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(OsStr::to_str);
        if name == Some("index.json") {
            continue;
        }
        if path.extension().and_then(OsStr::to_str) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(OsStr::to_str) else {
            continue;
        };
        validate_template_id(stem)?;
        let template = read_template_file(&path, stem)?;
        summaries.push(summary_of(&template));
    }
    sort_summaries(&mut summaries);
    let index = FcTemplateIndex {
        schema_version: FC_INDEX_SCHEMA_VERSION,
        templates: summaries,
    };
    write_json_file(&index_path(dir), &index)?;
    Ok(index)
}

fn load_index(dir: &Path) -> CommandResult<FcTemplateIndex> {
    let path = index_path(dir);
    if path.exists() {
        let mut index: FcTemplateIndex = read_json_file(&path)?;
        validate_index(&mut index)?;
        restore_missing_templates(dir, &index);
        return Ok(index);
    }
    if dir.exists() {
        return rebuild_index(dir);
    }
    Ok(FcTemplateIndex {
        schema_version: FC_INDEX_SCHEMA_VERSION,
        templates: Vec::new(),
    })
}

pub(crate) fn list_templates_in(dir: &Path) -> CommandResult<Vec<FcTemplateSummary>> {
    let mut index = load_index(dir)?;
    if index
        .templates
        .iter()
        .any(|summary| !template_file_path(dir, &summary.id).is_file())
    {
        index = rebuild_index(dir)?;
    }
    sort_summaries(&mut index.templates);
    Ok(index.templates)
}

pub(crate) fn get_template_in(dir: &Path, id: &str) -> CommandResult<FcTemplate> {
    validate_template_id(id)?;
    let path = template_file_path(dir, id);
    if !path.is_file() {
        return Err(fc_error(
            "FC_TEMPLATE_NOT_FOUND",
            "Footprint Check template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    read_template_file(&path, id)
}

fn safe_image_path(
    dir: &Path,
    template_id: &str,
    image: &FcReferenceImage,
) -> CommandResult<PathBuf> {
    validate_template_id(template_id)?;
    validate_image_id(&image.id)?;
    let extension = extension_for_mime(&image.mime_type).ok_or_else(|| {
        fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check reference image type is unsupported.",
            format!("{}: {}", image.id, image.mime_type),
        )
    })?;
    let expected_stored = canonical_stored_file(template_id, &image.id, extension);
    if image.stored_file.trim() != expected_stored {
        return Err(fc_error(
            "FC_TEMPLATE_INVALID",
            "Footprint Check reference image storedFile path is invalid.",
            format!("Expected '{}'.", expected_stored),
        ));
    }
    Ok(dir
        .join("images")
        .join(template_id)
        .join(format!("{}.{}", image.id, extension)))
}

struct PendingImageWrite {
    path: PathBuf,
    bytes: Vec<u8>,
}

fn cleanup_written_files(paths: &[PathBuf]) {
    for path in paths {
        let _ = fs::remove_file(path);
    }
}

fn persist_template_files(
    dir: &Path,
    template: &FcTemplate,
    new_writes: &[PendingImageWrite],
    existing: Option<&FcTemplate>,
) -> CommandResult<Vec<String>> {
    let mut index = load_index(dir)?;
    index.schema_version = FC_INDEX_SCHEMA_VERSION;
    index.templates.retain(|summary| summary.id != template.id);
    index.templates.push(summary_of(template));
    sort_summaries(&mut index.templates);

    let mut written_paths: Vec<PathBuf> = Vec::new();
    for pending in new_writes {
        if let Err(error) = write_new_bytes_atomic(&pending.path, &pending.bytes) {
            cleanup_written_files(&written_paths);
            return Err(error);
        }
        written_paths.push(pending.path.clone());
    }

    let template_path = template_file_path(dir, &template.id);
    let template_existed = template_path.is_file();
    if let Err(error) = write_json_file(&template_path, template) {
        cleanup_written_files(&written_paths);
        return Err(error);
    }
    if let Err(error) = write_json_file(&index_path(dir), &index) {
        if let Some(old) = existing {
            let _ = write_json_file(&template_path, old);
        } else if !template_existed {
            let _ = fs::remove_file(&template_path);
            let _ = fs::remove_file(backup_path(&template_path));
        }
        cleanup_written_files(&written_paths);
        return Err(error);
    }

    let mut warnings = Vec::new();
    if let Some(old) = existing {
        let final_ids: HashSet<&str> = template
            .reference_images
            .iter()
            .map(|image| image.id.as_str())
            .collect();
        for old_image in &old.reference_images {
            if final_ids.contains(old_image.id.as_str()) {
                continue;
            }
            match safe_image_path(dir, &old.id, old_image) {
                Ok(path) => match fs::remove_file(&path) {
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => warnings.push(format!(
                        "Failed to remove old reference image '{}': {error}",
                        old_image.id
                    )),
                },
                Err(error) => warnings.push(error.message),
            }
        }
    }
    Ok(warnings)
}

fn save_template_in(
    dir: &Path,
    incoming: FcTemplate,
    pending_images: Vec<FcPendingImage>,
) -> CommandResult<FcTemplateSaveResult> {
    let incoming_id = incoming.id.trim().to_string();
    let existing = if incoming_id.is_empty() {
        None
    } else {
        validate_template_id(&incoming_id)?;
        let path = template_file_path(dir, &incoming_id);
        if path.is_file() {
            Some(read_template_file(&path, &incoming_id)?)
        } else {
            return Err(fc_error(
                "FC_TEMPLATE_NOT_FOUND",
                "Footprint Check template not found.",
                format!("No template with id '{}'.", incoming_id),
            ));
        }
    };

    let now = now_ms();
    let template_id = if existing.is_none() && incoming_id.is_empty() {
        format!("fcs_{}", Uuid::new_v4().simple())
    } else {
        incoming_id.clone()
    };
    let mut template = incoming;
    template.id = template_id.clone();
    template.created_at = existing.as_ref().map(|item| item.created_at).unwrap_or(now);
    template.updated_at = now;

    let mut pending_map: HashMap<String, FcPendingImage> = HashMap::new();
    for pending in pending_images {
        validate_image_id(&pending.id)?;
        if pending_map.insert(pending.id.clone(), pending).is_some() {
            return Err(fc_error(
                "FC_IMAGE_ID_INVALID",
                "Pending reference image ids must be unique.",
                String::new(),
            ));
        }
    }

    let client_refs = template.reference_images.clone();
    let mut final_refs: Vec<FcReferenceImage> = Vec::new();
    let mut new_writes: Vec<PendingImageWrite> = Vec::new();
    let mut seen_final_ids: HashSet<String> = HashSet::new();
    let new_images_dir = template_images_dir(dir, &template_id);

    for client_ref in client_refs {
        validate_image_id(&client_ref.id)?;
        if !seen_final_ids.insert(client_ref.id.clone()) {
            return Err(fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image ids must be unique.",
                client_ref.id,
            ));
        }
        let mut overlay_state = client_ref.overlay_state.clone();
        normalize_overlay_state(&mut overlay_state)?;
        if let Some(pending) = pending_map.get(&client_ref.id) {
            let conflicts_existing = existing
                .as_ref()
                .map(|old| old.reference_images.iter().any(|item| item.id == client_ref.id))
                .unwrap_or(false);
            if conflicts_existing {
                return Err(fc_error(
                    "FC_IMAGE_ID_INVALID",
                    "A pending reference image id conflicts with an existing stored image.",
                    client_ref.id,
                ));
            }
            let raw = base64_decode(&pending.data_base64).map_err(|detail| {
                fc_error(
                    "FC_IMAGE_BASE64_INVALID",
                    "Footprint Check reference image data is not valid base64.",
                    format!("{}: {detail}", pending.id),
                )
            })?;
            if raw.len() > FC_MAX_IMAGE_BYTES {
                return Err(fc_error(
                    "FC_IMAGE_SINGLE_TOO_LARGE",
                    "Reference image exceeds the 10 MB single-image limit.",
                    format!("{}: {} bytes", pending.file_name, raw.len()),
                ));
            }
            let validated = validate_image_bytes(raw).map_err(|detail| {
                fc_error(
                    "FC_IMAGE_INVALID",
                    "Footprint Check reference image is invalid.",
                    format!("{}: {detail}", pending.file_name),
                )
            })?;
            let size_bytes = validated.bytes.len() as u64;
            let display_source = if !pending.file_name.trim().is_empty() {
                pending.file_name.as_str()
            } else {
                client_ref.file_name.as_str()
            };
            let file_name = sanitize_file_name(display_source, &validated.extension);
            let stored_file = canonical_stored_file(&template_id, &client_ref.id, &validated.extension);
            final_refs.push(FcReferenceImage {
                id: client_ref.id.clone(),
                file_name,
                stored_file,
                mime_type: validated.mime_type.clone(),
                size_bytes,
                width: validated.width,
                height: validated.height,
                sha256: validated.sha256.clone(),
                added_at: now,
                overlay_state,
            });
            new_writes.push(PendingImageWrite {
                path: new_images_dir.join(format!("{}.{}", client_ref.id, validated.extension)),
                bytes: validated.bytes,
            });
        } else if let Some(old_ref) = existing.as_ref().and_then(|old| {
            old.reference_images
                .iter()
                .find(|item| item.id == client_ref.id)
        }) {
            let mut kept = old_ref.clone();
            kept.overlay_state = overlay_state;
            final_refs.push(kept);
        } else {
            return Err(fc_error(
                "FC_IMAGE_PENDING_MISSING",
                "A new reference image is missing its image data.",
                format!("Image '{}' has no pending image data.", client_ref.id),
            ));
        }
    }

    template.reference_images = final_refs;
    normalize_validate_template(&mut template)?;
    validate_reference_image_limits(&template.reference_images)?;

    let warnings = persist_template_files(dir, &template, &new_writes, existing.as_ref())?;
    Ok(FcTemplateSaveResult { template, warnings })
}

fn delete_template_in(dir: &Path, id: &str) -> CommandResult<FcDeleteTemplateResult> {
    validate_template_id(id)?;
    let mut index = load_index(dir)?;
    let before = index.templates.len();
    index.templates.retain(|summary| summary.id != id);
    if index.templates.len() == before {
        return Err(fc_error(
            "FC_TEMPLATE_NOT_FOUND",
            "Footprint Check template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    let path = template_file_path(dir, id);
    let staged_path = dir.join(format!(".{id}.{}.deleting.tmp", Uuid::new_v4()));
    let staged = path.is_file();
    if staged {
        fs::rename(&path, &staged_path).map_err(|error| {
            fc_error(
                "FC_DELETE_FAILED",
                "Failed to stage the Footprint Check template file for deletion.",
                format!("{}: {error}", path.display()),
            )
        })?;
    }
    if let Err(error) = write_json_file(&index_path(dir), &index) {
        if staged {
            let _ = fs::rename(&staged_path, &path);
        }
        return Err(error);
    }
    if staged {
        let _ = fs::remove_file(&staged_path);
    }
    let _ = fs::remove_file(backup_path(&path));

    let mut warnings = Vec::new();
    let image_dir = template_images_dir(dir, id);
    if image_dir.exists() {
        if let Err(error) = fs::remove_dir_all(&image_dir) {
            warnings.push(format!(
                "Failed to remove reference image directory for template '{id}': {error}"
            ));
        }
    }
    Ok(FcDeleteTemplateResult {
        deleted: id.to_string(),
        warnings,
    })
}

fn duplicate_template_in(
    dir: &Path,
    source_id: &str,
    new_name: Option<&str>,
) -> CommandResult<FcTemplateSaveResult> {
    validate_template_id(source_id)?;
    let source = get_template_in(dir, source_id)?;
    let new_id = format!("fcs_{}", Uuid::new_v4().simple());
    let now = now_ms();
    let mut copy = source.clone();
    copy.id = new_id.clone();
    copy.name = match new_name.map(str::trim).filter(|item| !item.is_empty()) {
        Some(name) => truncate_chars(name, FC_MAX_TEMPLATE_NAME_CHARS),
        None => {
            let base = truncate_chars(&source.name, FC_MAX_TEMPLATE_NAME_CHARS.saturating_sub(7));
            format!("{base} (Copy)")
        }
    };
    copy.created_at = now;
    copy.updated_at = now;

    let new_images_dir = template_images_dir(dir, &new_id);
    let mut new_writes: Vec<PendingImageWrite> = Vec::new();
    for image in &mut copy.reference_images {
        let source_path = safe_image_path(dir, source_id, image)?;
        let bytes = fs::read(&source_path).map_err(|error| {
            fc_error(
                "FC_IMAGE_MISSING",
                "Footprint Check reference image copy is missing.",
                format!("{}: {error}", source_path.display()),
            )
        })?;
        if bytes.len() > FC_MAX_IMAGE_BYTES {
            return Err(fc_error(
                "FC_IMAGE_SINGLE_TOO_LARGE",
                "Reference image exceeds the 10 MB single-image limit.",
                image.id.clone(),
            ));
        }
        let extension = extension_for_mime(&image.mime_type).ok_or_else(|| {
            fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check reference image type is unsupported.",
                image.mime_type.clone(),
            )
        })?;
        image.stored_file = canonical_stored_file(&new_id, &image.id, extension);
        new_writes.push(PendingImageWrite {
            path: new_images_dir.join(format!("{}.{}", image.id, extension)),
            bytes,
        });
    }
    normalize_validate_template(&mut copy)?;
    let warnings = persist_template_files(dir, &copy, &new_writes, None)?;
    Ok(FcTemplateSaveResult {
        template: copy,
        warnings,
    })
}

fn get_template_image_in(
    dir: &Path,
    template_id: &str,
    image_id: &str,
) -> CommandResult<FcTemplateImagePayload> {
    validate_template_id(template_id)?;
    validate_image_id(image_id)?;
    let template = get_template_in(dir, template_id)?;
    let image = template
        .reference_images
        .iter()
        .find(|item| item.id == image_id)
        .ok_or_else(|| {
            fc_error(
                "FC_IMAGE_MISSING",
                "Footprint Check reference image was not found in the template.",
                format!("template '{template_id}', image '{image_id}'"),
            )
        })?;
    let path = safe_image_path(dir, template_id, image)?;
    let bytes = fs::read(&path).map_err(|error| {
        fc_error(
            "FC_IMAGE_MISSING",
            "Footprint Check reference image copy is missing.",
            format!("{}: {error}", path.display()),
        )
    })?;
    if bytes.len() > FC_MAX_IMAGE_BYTES {
        return Err(fc_error(
            "FC_IMAGE_SINGLE_TOO_LARGE",
            "Reference image exceeds the 10 MB single-image limit.",
            image_id.to_string(),
        ));
    }
    Ok(FcTemplateImagePayload {
        image_id: image.id.clone(),
        mime_type: image.mime_type.clone(),
        data_base64: base64_encode(&bytes),
        width: image.width,
        height: image.height,
    })
}

fn import_template_in(
    dir: &Path,
    content: &str,
    name_override: Option<&str>,
) -> CommandResult<FcImportTemplateResult> {
    if content.len() > FC_MAX_IMPORT_BYTES {
        return Err(fc_error(
            "FC_IMPORT_TOO_LARGE",
            "Footprint Check template JSON is too large.",
            format!(
                "Input is {} bytes; limit is {} bytes.",
                content.len(),
                FC_MAX_IMPORT_BYTES
            ),
        ));
    }
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(fc_error(
            "FC_IMPORT_EMPTY",
            "Footprint Check template JSON is empty.",
            String::new(),
        ));
    }
    let value: Value = serde_json::from_str(trimmed).map_err(|error| {
        fc_error(
            "FC_IMPORT_PARSE_FAILED",
            "Footprint Check template JSON is invalid.",
            error.to_string(),
        )
    })?;
    let object = value.as_object().ok_or_else(|| {
        fc_error(
            "FC_IMPORT_PARSE_FAILED",
            "Footprint Check template JSON must be an object.",
            String::new(),
        )
    })?;
    let (template_value, embedded_value) = if object.contains_key("format") {
        let format = object
            .get("format")
            .and_then(Value::as_str)
            .unwrap_or("");
        if !format.eq_ignore_ascii_case(FC_EXPORT_FORMAT) {
            return Err(fc_error(
                "FC_IMPORT_FORMAT_UNSUPPORTED",
                "Footprint Check template export format is unsupported.",
                format.to_string(),
            ));
        }
        let format_version = object
            .get("formatVersion")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        if format_version != FC_EXPORT_FORMAT_VERSION as u64 {
            return Err(fc_error(
                "FC_IMPORT_VERSION_UNSUPPORTED",
                "Footprint Check template export version is unsupported.",
                format!("Found formatVersion {format_version}."),
            ));
        }
        let template_value = object.get("template").cloned().ok_or_else(|| {
            fc_error(
                "FC_IMPORT_PARSE_FAILED",
                "Footprint Check template export is missing its template object.",
                String::new(),
            )
        })?;
        let embedded_value = object
            .get("embeddedImages")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        (template_value, embedded_value)
    } else {
        (value.clone(), Value::Array(Vec::new()))
    };
    if !template_value.is_object() {
        return Err(fc_error(
            "FC_IMPORT_PARSE_FAILED",
            "Footprint Check template JSON has an invalid structure.",
            String::new(),
        ));
    }
    if template_value.get("schemaVersion").is_none() {
        return Err(fc_error(
            "FC_IMPORT_PARSE_FAILED",
            "Footprint Check template JSON is missing its schemaVersion field.",
            String::new(),
        ));
    }
    let mut embedded_map: HashMap<String, (String, String)> = HashMap::new();
    match &embedded_value {
        Value::Array(items) => {
            if items.len() > 64 {
                return Err(fc_error(
                    "FC_IMPORT_PARSE_FAILED",
                    "Footprint Check template export contains too many embedded images.",
                    format!("Found {} entries.", items.len()),
                ));
            }
            for item in items {
                let entry = item.as_object().ok_or_else(|| {
                    fc_error(
                        "FC_IMPORT_PARSE_FAILED",
                        "Footprint Check embedded image entry is invalid.",
                        String::new(),
                    )
                })?;
                let id = entry
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                validate_image_id(&id)?;
                let data = entry
                    .get("dataBase64")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if data.len() > FC_MAX_BASE64_IMAGE_CHARS {
                    return Err(fc_error(
                        "FC_IMAGE_SINGLE_TOO_LARGE",
                        "Embedded reference image exceeds the 10 MB single-image limit.",
                        id,
                    ));
                }
                let file_name = entry
                    .get("fileName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if embedded_map.insert(id.clone(), (file_name, data)).is_some() {
                    return Err(fc_error(
                        "FC_IMPORT_PARSE_FAILED",
                        "Footprint Check embedded image ids must be unique.",
                        id,
                    ));
                }
            }
        }
        Value::Null => {}
        _ => {
            return Err(fc_error(
                "FC_IMPORT_PARSE_FAILED",
                "Footprint Check embeddedImages must be an array.",
                String::new(),
            ));
        }
    }

    let mut template: FcTemplate = serde_json::from_value(template_value).map_err(|error| {
        fc_error(
            "FC_IMPORT_PARSE_FAILED",
            "Footprint Check template JSON has an invalid structure.",
            error.to_string(),
        )
    })?;
    if template.schema_version != FC_TEMPLATE_SCHEMA_VERSION
        && template.schema_version != FC_LEGACY_TEMPLATE_SCHEMA_VERSION
    {
        return Err(fc_error(
            "FC_IMPORT_VERSION_UNSUPPORTED",
            "Footprint Check template schema version is unsupported.",
            format!(
                "Found schemaVersion {}, expected {} or legacy {}.",
                template.schema_version,
                FC_TEMPLATE_SCHEMA_VERSION,
                FC_LEGACY_TEMPLATE_SCHEMA_VERSION
            ),
        ));
    }
    let now = now_ms();
    let new_id = format!("fcs_{}", Uuid::new_v4().simple());
    template.id = new_id.clone();
    template.created_at = now;
    template.updated_at = now;
    if let Some(override_name) = name_override.map(str::trim).filter(|item| !item.is_empty()) {
        template.name = truncate_chars(override_name, FC_MAX_TEMPLATE_NAME_CHARS);
    }

    let incoming_refs = template.reference_images.clone();
    let mut final_refs: Vec<FcReferenceImage> = Vec::new();
    let mut new_writes: Vec<PendingImageWrite> = Vec::new();
    let mut seen_final_ids: HashSet<String> = HashSet::new();
    let mut images_skipped = 0usize;
    let new_images_dir = template_images_dir(dir, &new_id);

    for incoming_ref in incoming_refs {
        validate_image_id(&incoming_ref.id)?;
        if !seen_final_ids.insert(incoming_ref.id.clone()) {
            return Err(fc_error(
                "FC_IMPORT_PARSE_FAILED",
                "Footprint Check imported reference image ids must be unique.",
                incoming_ref.id,
            ));
        }
        let mut overlay_state = incoming_ref.overlay_state.clone();
        normalize_overlay_state(&mut overlay_state)?;
        let Some((embedded_file_name, data_base64)) = embedded_map.remove(&incoming_ref.id) else {
            images_skipped += 1;
            continue;
        };
        if data_base64.trim().is_empty() {
            images_skipped += 1;
            continue;
        }
        let raw = base64_decode(&data_base64).map_err(|detail| {
            fc_error(
                "FC_IMAGE_BASE64_INVALID",
                "Imported Footprint Check reference image data is not valid base64.",
                format!("{}: {detail}", incoming_ref.id),
            )
        })?;
        if raw.len() > FC_MAX_IMAGE_BYTES {
            return Err(fc_error(
                "FC_IMAGE_SINGLE_TOO_LARGE",
                "Imported reference image exceeds the 10 MB single-image limit.",
                format!("{}: {} bytes", incoming_ref.id, raw.len()),
            ));
        }
        let validated = validate_image_bytes(raw).map_err(|detail| {
            fc_error(
                "FC_IMAGE_INVALID",
                "Imported Footprint Check reference image is invalid.",
                format!("{}: {detail}", incoming_ref.id),
            )
        })?;
        let source_name = if !embedded_file_name.trim().is_empty() {
            embedded_file_name.as_str()
        } else {
            incoming_ref.file_name.as_str()
        };
        let file_name = sanitize_file_name(source_name, &validated.extension);
        let stored_file = canonical_stored_file(&new_id, &incoming_ref.id, &validated.extension);
        let size_bytes = validated.bytes.len() as u64;
        final_refs.push(FcReferenceImage {
            id: incoming_ref.id.clone(),
            file_name,
            stored_file,
            mime_type: validated.mime_type.clone(),
            size_bytes,
            width: validated.width,
            height: validated.height,
            sha256: validated.sha256.clone(),
            added_at: if incoming_ref.added_at > 0 {
                incoming_ref.added_at
            } else {
                now
            },
            overlay_state,
        });
        new_writes.push(PendingImageWrite {
            path: new_images_dir.join(format!("{}.{}", incoming_ref.id, validated.extension)),
            bytes: validated.bytes,
        });
    }
    if !embedded_map.is_empty() {
        let mut leftover: Vec<String> = embedded_map.keys().cloned().collect();
        leftover.sort();
        return Err(fc_error(
            "FC_IMPORT_PARSE_FAILED",
            "Footprint Check embedded image data does not match template referenceImages.",
            leftover.join(", "),
        ));
    }
    template.reference_images = final_refs;
    normalize_validate_template(&mut template)?;
    validate_reference_image_limits(&template.reference_images)?;
    let images_imported = template.reference_images.len();
    let warnings = persist_template_files(dir, &template, &new_writes, None)?;
    Ok(FcImportTemplateResult {
        template,
        warnings,
        images_imported,
        images_skipped,
    })
}

fn export_template_in(
    dir: &Path,
    id: &str,
    include_images: bool,
) -> CommandResult<FcTemplateExportResult> {
    let template = get_template_in(dir, id)?;
    let mut embedded_images: Vec<FcEmbeddedImageExport> = Vec::new();
    if include_images {
        for image in &template.reference_images {
            let path = safe_image_path(dir, &template.id, image)?;
            let bytes = fs::read(&path).map_err(|error| {
                fc_error(
                    "FC_IMAGE_MISSING",
                    "Footprint Check reference image copy is missing.",
                    format!("{}: {error}", path.display()),
                )
            })?;
            if bytes.len() > FC_MAX_IMAGE_BYTES {
                return Err(fc_error(
                    "FC_IMAGE_SINGLE_TOO_LARGE",
                    "Reference image exceeds the 10 MB single-image limit.",
                    image.id.clone(),
                ));
            }
            embedded_images.push(FcEmbeddedImageExport {
                id: image.id.clone(),
                file_name: image.file_name.clone(),
                mime_type: image.mime_type.clone(),
                data_base64: base64_encode(&bytes),
            });
        }
    }
    let image_count = embedded_images.len();
    let doc = FcTemplateExportDoc {
        format: FC_EXPORT_FORMAT.to_string(),
        format_version: FC_EXPORT_FORMAT_VERSION,
        exported_at: now_ms(),
        include_images,
        template,
        embedded_images,
    };
    let mut content = serde_json::to_string_pretty(&doc).map_err(|error| {
        fc_error(
            "FC_SERIALIZE_FAILED",
            "Failed to serialize the Footprint Check template export.",
            error.to_string(),
        )
    })?;
    content.push('\n');
    let suggested_file_name = format!(
        "footprint-check-{}.json",
        sanitize_file_stem(&doc.template.name)
    );
    Ok(FcTemplateExportResult {
        suggested_file_name,
        content,
        include_images,
        image_count,
    })
}

// -- Board snapshot and measurements ----------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SkillBoardSnapshot {
    ok: bool,
    error: String,
    design_name: String,
    design_path: String,
    units: String,
    accuracy: i32,
    read_only: bool,
    design_modified: bool,
    allegro_version: String,
    component_count: usize,
    #[allow(dead_code)]
    symbol_count: usize,
    unique_group_count: usize,
    warnings: Vec<String>,
    groups: Vec<SkillGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcBBox {
    pub min_x_mm: f64,
    pub min_y_mm: f64,
    pub max_x_mm: f64,
    pub max_y_mm: f64,
}

impl FcBBox {
    fn is_valid(&self) -> bool {
        self.min_x_mm.is_finite()
            && self.min_y_mm.is_finite()
            && self.max_x_mm.is_finite()
            && self.max_y_mm.is_finite()
            && self.max_x_mm >= self.min_x_mm
            && self.max_y_mm >= self.min_y_mm
    }

    fn width(&self) -> f64 {
        (self.max_x_mm - self.min_x_mm).max(0.0)
    }

    fn height(&self) -> f64 {
        (self.max_y_mm - self.min_y_mm).max(0.0)
    }

    fn max_dim(&self) -> f64 {
        self.width().max(self.height())
    }

    fn center(&self) -> (f64, f64) {
        (
            (self.min_x_mm + self.max_x_mm) / 2.0,
            (self.min_y_mm + self.max_y_mm) / 2.0,
        )
    }

    fn union(&self, other: &FcBBox) -> FcBBox {
        FcBBox {
            min_x_mm: self.min_x_mm.min(other.min_x_mm),
            min_y_mm: self.min_y_mm.min(other.min_y_mm),
            max_x_mm: self.max_x_mm.max(other.max_x_mm),
            max_y_mm: self.max_y_mm.max(other.max_y_mm),
        }
    }

    fn contains_bbox(&self, other: &FcBBox, eps: f64) -> bool {
        other.min_x_mm >= self.min_x_mm - eps
            && other.min_y_mm >= self.min_y_mm - eps
            && other.max_x_mm <= self.max_x_mm + eps
            && other.max_y_mm <= self.max_y_mm + eps
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcGeomSegment {
    pub kind: String,
    pub x1_mm: f64,
    pub y1_mm: f64,
    pub x2_mm: f64,
    pub y2_mm: f64,
    pub width_mm: f64,
    pub is_circle: bool,
    pub center_x_mm: Option<f64>,
    pub center_y_mm: Option<f64>,
    pub radius_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcGeometryObject {
    pub id: String,
    pub layer: String,
    pub side: String,
    pub object_kind: String,
    pub bbox: FcBBox,
    pub segments: Vec<FcGeomSegment>,
    pub segment_count: usize,
    pub truncated: bool,
    pub shape_only: bool,
    pub is_circle: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcTextObject {
    pub refdes: String,
    pub layer: String,
    pub text: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub rotation_deg: f64,
    pub mirrored: bool,
    pub bbox: Option<FcBBox>,
    pub has_bbox: bool,
    pub height_mm: f64,
    pub line_width_mm: f64,
    pub width_mm: f64,
    pub char_space_mm: f64,
    pub metrics_valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcModel3d {
    pub available: bool,
    pub present: bool,
    pub envelope_x_mm: Option<f64>,
    pub envelope_y_mm: Option<f64>,
    pub envelope_z_mm: Option<f64>,
    pub offset_x_mm: Option<f64>,
    pub offset_y_mm: Option<f64>,
    pub offset_z_mm: Option<f64>,
    pub rotation_deg: Option<f64>,
    pub scale: Option<f64>,
    pub reason_code: String,
    pub reason_detail: String,
    pub source: String,
}

impl Default for FcModel3d {
    fn default() -> Self {
        Self {
            available: false,
            present: false,
            envelope_x_mm: None,
            envelope_y_mm: None,
            envelope_z_mm: None,
            offset_x_mm: None,
            offset_y_mm: None,
            offset_z_mm: None,
            rotation_deg: None,
            scale: None,
            reason_code: "model3d_unavailable".to_string(),
            reason_detail: String::new(),
            source: String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SkillGroup {
    footprint_name: String,
    symbol_name: String,
    representative_x_mm: f64,
    representative_y_mm: f64,
    representative_rotation_deg: f64,
    representative_mirrored: bool,
    instances: Vec<FcInstance>,
    pins: Vec<SkillPin>,
    package_geometry: Vec<FcGeometryObject>,
    model3d: FcModel3d,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SkillPin {
    number: String,
    padstack: String,
    x_mm: f64,
    y_mm: f64,
    rotation_deg: f64,
    is_through: bool,
    is_mechanical: bool,
    pad_width_mm: f64,
    pad_height_mm: f64,
    pad_figure: String,
    pad_valid: bool,
    hole_type: String,
    drill_diameter_mm: f64,
    drill_width_mm: f64,
    drill_height_mm: f64,
    plating: String,
    padstack_usage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcLayerCounts {
    pub top: usize,
    pub bottom: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcInstance {
    pub refdes: String,
    pub layer: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub rotation_deg: f64,
    pub mirrored: bool,
    pub texts: Vec<FcTextObject>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcIssue {
    pub code: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcPin {
    pub number: String,
    pub padstack: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub local_x_mm: f64,
    pub local_y_mm: f64,
    pub rotation_deg: f64,
    pub local_rotation_deg: f64,
    pub is_through: bool,
    pub is_mechanical: bool,
    pub pad_class: String,
    pub pad_width_mm: f64,
    pub pad_height_mm: f64,
    pub pad_figure: String,
    pub pad_shape: String,
    pub pad_valid: bool,
    pub hole_type: String,
    pub drill_diameter_mm: f64,
    pub drill_width_mm: f64,
    pub drill_height_mm: f64,
    pub plating: String,
    pub padstack_usage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcMeasureValue {
    pub key: String,
    pub kind: String,
    pub unit: String,
    pub available: bool,
    pub uncertain: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub median: Option<f64>,
    pub dominant: Option<f64>,
    pub value_text: String,
    pub extreme_min_label: String,
    pub extreme_max_label: String,
    pub reason_code: String,
    pub reason_detail: String,
    pub notes: Vec<FcIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcFootprintGroup {
    pub footprint_name: String,
    pub symbol_name: String,
    pub library_path: String,
    pub source_hint: String,
    pub refdes: Vec<String>,
    pub instance_count: usize,
    pub layer_counts: FcLayerCounts,
    pub layers: Vec<String>,
    pub pin_count: usize,
    pub total_pin_count: usize,
    pub mechanical_pin_count: usize,
    pub locating_hole_count: usize,
    pub mount_type: String,
    pub symbol_type: String,
    pub representative: FcInstance,
    pub instances: Vec<FcInstance>,
    pub pins: Vec<FcPin>,
    pub package_geometry: Vec<FcGeometryObject>,
    pub model3d: FcModel3d,
    pub measurements: Vec<FcMeasureValue>,
    pub diagnostics: Vec<FcIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcBoardSnapshot {
    pub schema_version: u32,
    pub snapshot_id: String,
    pub captured_at: u64,
    pub app_version: String,
    pub design_name: String,
    pub design_path: String,
    pub units: String,
    pub accuracy: i32,
    pub read_only: bool,
    pub design_modified: bool,
    pub allegro_version: String,
    pub component_count: usize,
    pub unique_group_count: usize,
    pub warnings: Vec<String>,
    pub groups: Vec<FcFootprintGroup>,
}

#[derive(Debug, Clone)]
struct Sample {
    value: f64,
    label: String,
}

fn normalize_angle(deg: f64) -> f64 {
    let mut value = deg % 360.0;
    if value < 0.0 {
        value += 360.0;
    }
    if (value - 360.0).abs() < 0.001 || value.abs() < 0.001 {
        0.0
    } else {
        value
    }
}

fn normalize_local_offset(dx: f64, dy: f64, rotation_deg: f64) -> (f64, f64) {
    let radians = rotation_deg.to_radians();
    let cos_v = radians.cos();
    let sin_v = radians.sin();
    (
        dx * cos_v + dy * sin_v,
        -dx * sin_v + dy * cos_v,
    )
}

fn is_electrical_pin(pin: &FcPin) -> bool {
    matches!(
        pin.pad_class.as_str(),
        FC_PAD_CLASS_PERIPHERAL | FC_PAD_CLASS_EXPOSED
    )
}

fn is_locating_hole_pin_auto(pin: &FcPin) -> bool {
    if !pin.is_mechanical {
        return false;
    }
    let has_hole = pin.drill_diameter_mm > 0.0
        || pin.drill_width_mm > 0.0
        || pin.drill_height_mm > 0.0
        || (!pin.hole_type.trim().is_empty() && trim_upper(&pin.hole_type) != "NONE");
    if !has_hole {
        return false;
    }
    let plating = trim_upper(&pin.plating);
    let padstack = trim_upper(&pin.padstack);
    let usage = trim_upper(&pin.padstack_usage);
    let non_plated = plating.contains("NON_PLATED")
        || plating.contains("NON-PLATED")
        || plating.contains("NPTH")
        || padstack.contains("NPTH");
    let mechanical_usage = usage.contains("MECHANICAL_HOLE") || usage == "MECH_HOLE";
    non_plated
        || (mechanical_usage && !pin.pad_valid)
        || (pin.number.trim().is_empty() && !pin.pad_valid)
}

fn classify_mount_type(pins: &[FcPin]) -> String {
    let electrical: Vec<&FcPin> = pins.iter().filter(|pin| is_electrical_pin(pin)).collect();
    let source: Vec<&FcPin> = if electrical.is_empty() {
        pins.iter().collect()
    } else {
        electrical
    };
    if source.is_empty() {
        return "UNKNOWN".to_string();
    }
    let pth_count = source
        .iter()
        .filter(|pin| {
            pin.is_through
                || pin.drill_diameter_mm > 0.0
                || pin.drill_width_mm > 0.0
                || pin.drill_height_mm > 0.0
        })
        .count();
    if pth_count == 0 {
        "SMD".to_string()
    } else if pth_count == source.len() {
        "PTH".to_string()
    } else {
        "MIX".to_string()
    }
}

fn classify_symbol_type(pins: &[FcPin]) -> String {
    if pins.is_empty() {
        "no_pin".to_string()
    } else if pins.iter().all(|pin| {
        matches!(
            pin.pad_class.as_str(),
            FC_PAD_CLASS_MECHANICAL | FC_PAD_CLASS_LOCATING_HOLE
        )
    }) {
        "mechanical".to_string()
    } else {
        "package".to_string()
    }
}

fn classify_pad_shape_from_raw(figure: &str, pad_valid: bool) -> String {
    if !pad_valid {
        return "unknown".to_string();
    }
    match trim_upper(figure).as_str() {
        "RECTANGLE" => "rectangle",
        "SQUARE" => "square",
        "CIRCLE" | "ROUND" => "circle",
        "OBLONG" | "OBLONG_X" | "OBLONG_Y" | "OVAL" | "SLOT" => "oblong",
        "ROUNDED_RECTANGLE" | "ROUNDED_RECT" | "ROUNDRECT" => "rounded_rectangle",
        "SHAPE" => "custom",
        _ => "unknown",
    }
    .to_string()
}

fn median_of_unsorted(mut values: Vec<f64>) -> f64 {
    values.sort_by(|a, b| a.total_cmp(b));
    median_of_sorted(&values)
}

fn classify_pad_roles(pins: &mut [FcPin]) {
    for pin in pins.iter_mut() {
        pin.pad_class = if pin.is_mechanical {
            if is_locating_hole_pin_auto(pin) {
                FC_PAD_CLASS_LOCATING_HOLE
            } else {
                FC_PAD_CLASS_MECHANICAL
            }
        } else {
            FC_PAD_CLASS_PERIPHERAL
        }
        .to_string();
    }
    let valid_indices: Vec<usize> = pins
        .iter()
        .enumerate()
        .filter(|(_, pin)| {
            pin.pad_class == FC_PAD_CLASS_PERIPHERAL
                && pin.pad_valid
                && pin.pad_width_mm.is_finite()
                && pin.pad_height_mm.is_finite()
                && pin.pad_width_mm > 0.0
                && pin.pad_height_mm > 0.0
        })
        .map(|(index, _)| index)
        .collect();
    if valid_indices.len() < 3 {
        return;
    }
    let areas: Vec<f64> = valid_indices
        .iter()
        .map(|&index| pins[index].pad_width_mm * pins[index].pad_height_mm)
        .collect();
    let widths: Vec<f64> = valid_indices
        .iter()
        .map(|&index| pins[index].pad_width_mm)
        .collect();
    let heights: Vec<f64> = valid_indices
        .iter()
        .map(|&index| pins[index].pad_height_mm)
        .collect();
    let median_area = median_of_unsorted(areas);
    let median_width = median_of_unsorted(widths);
    let median_height = median_of_unsorted(heights);
    if median_area <= 0.0 || median_width <= 0.0 || median_height <= 0.0 {
        return;
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &index in &valid_indices {
        let pin = &pins[index];
        min_x = min_x.min(pin.local_x_mm);
        max_x = max_x.max(pin.local_x_mm);
        min_y = min_y.min(pin.local_y_mm);
        max_y = max_y.max(pin.local_y_mm);
    }
    let span_x = max_x - min_x;
    let span_y = max_y - min_y;
    let max_span = span_x.max(span_y);
    if !max_span.is_finite() || max_span <= 0.01 {
        return;
    }
    let center_x = (min_x + max_x) / 2.0;
    let center_y = (min_y + max_y) / 2.0;
    let center_tolerance = (max_span * 0.15).max(0.35);
    let candidates: Vec<usize> = valid_indices
        .iter()
        .copied()
        .filter(|&index| {
            let pin = &pins[index];
            if pin.is_through {
                return false;
            }
            let area = pin.pad_width_mm * pin.pad_height_mm;
            let distance = ((pin.local_x_mm - center_x).powi(2)
                + (pin.local_y_mm - center_y).powi(2))
            .sqrt();
            area >= median_area * 4.0
                && (pin.pad_width_mm >= median_width * 1.5
                    || pin.pad_height_mm >= median_height * 1.5)
                && distance <= center_tolerance
        })
        .collect();
    if candidates.is_empty() || candidates.len() + 2 > valid_indices.len() {
        return;
    }
    for index in candidates {
        pins[index].pad_class = FC_PAD_CLASS_EXPOSED.to_string();
    }
}

fn pin_selector_set(values: &[String]) -> HashSet<String> {
    values
        .iter()
        .map(|value| value.trim().to_ascii_uppercase())
        .filter(|value| !value.is_empty())
        .collect()
}

fn pin_matches_selector(set: &HashSet<String>, pin: &FcPin, index: usize) -> bool {
    if set.is_empty() {
        return false;
    }
    let number = pin.number.trim().to_ascii_uppercase();
    if !number.is_empty() && set.contains(&number) {
        return true;
    }
    set.contains(&format!("#{}", index + 1))
}

fn apply_pin_role_overrides(pins: &mut [FcPin], overrides: &FcPinRoleOverrides) {
    let exposed_set = pin_selector_set(&overrides.exposed_pin_numbers);
    let mechanical_set = pin_selector_set(&overrides.mechanical_pin_numbers);
    let locating_set = pin_selector_set(&overrides.locating_hole_pin_numbers);
    if exposed_set.is_empty() && mechanical_set.is_empty() && locating_set.is_empty() {
        return;
    }
    for (index, pin) in pins.iter_mut().enumerate() {
        let matched_exposed = pin_matches_selector(&exposed_set, pin, index);
        let matched_mechanical = pin_matches_selector(&mechanical_set, pin, index);
        let matched_locating = pin_matches_selector(&locating_set, pin, index);
        if matched_locating {
            pin.pad_class = FC_PAD_CLASS_LOCATING_HOLE.to_string();
        } else if matched_mechanical {
            pin.pad_class = FC_PAD_CLASS_MECHANICAL.to_string();
        } else if matched_exposed && !pin.is_mechanical {
            pin.pad_class = FC_PAD_CLASS_EXPOSED.to_string();
        } else if !exposed_set.is_empty()
            && !pin.is_mechanical
            && matches!(
                pin.pad_class.as_str(),
                FC_PAD_CLASS_EXPOSED | FC_PAD_CLASS_PERIPHERAL
            )
        {
            pin.pad_class = FC_PAD_CLASS_PERIPHERAL.to_string();
        }
    }
}

fn pin_display_label(pin: &FcPin, index: usize) -> String {
    let trimmed = pin.number.trim();
    if trimmed.is_empty() {
        format!("#{}", index + 1)
    } else {
        trimmed.to_string()
    }
}

fn join_limited(items: &[String], limit: usize) -> String {
    let mut unique: Vec<String> = Vec::new();
    for item in items {
        if !unique.iter().any(|existing| existing == item) {
            unique.push(item.clone());
        }
    }
    unique.sort();
    if unique.len() > limit {
        let shown = unique.into_iter().take(limit).collect::<Vec<_>>().join(", ");
        format!("{shown}, +{}", limit)
    } else {
        unique.join(", ")
    }
}

fn unavailable_measurement(
    key: &str,
    kind: &str,
    unit: &str,
    reason_code: &str,
    reason_detail: &str,
    notes: Vec<FcIssue>,
) -> FcMeasureValue {
    FcMeasureValue {
        key: key.to_string(),
        kind: kind.to_string(),
        unit: unit.to_string(),
        available: false,
        uncertain: false,
        min: None,
        max: None,
        median: None,
        dominant: None,
        value_text: String::new(),
        extreme_min_label: String::new(),
        extreme_max_label: String::new(),
        reason_code: reason_code.to_string(),
        reason_detail: reason_detail.to_string(),
        notes,
    }
}

fn median_of_sorted(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        values[middle]
    } else {
        (values[middle - 1] + values[middle]) / 2.0
    }
}

fn build_numeric_measurement(
    key: &str,
    samples: Vec<Sample>,
    dominant: Option<f64>,
    uncertain: bool,
    reason_code: &str,
    reason_detail: &str,
    notes: Vec<FcIssue>,
) -> FcMeasureValue {
    if samples.is_empty() {
        return unavailable_measurement(key, "number", "mm", reason_code, reason_detail, notes);
    }
    let mut sorted = samples;
    sorted.sort_by(|a, b| a.value.total_cmp(&b.value));
    let values: Vec<f64> = sorted.iter().map(|sample| sample.value).collect();
    let min_sample = &sorted[0];
    let max_sample = &sorted[sorted.len() - 1];
    FcMeasureValue {
        key: key.to_string(),
        kind: "number".to_string(),
        unit: "mm".to_string(),
        available: true,
        uncertain,
        min: Some(min_sample.value),
        max: Some(max_sample.value),
        median: Some(median_of_sorted(&values)),
        dominant,
        value_text: String::new(),
        extreme_min_label: min_sample.label.clone(),
        extreme_max_label: max_sample.label.clone(),
        reason_code: reason_code.to_string(),
        reason_detail: reason_detail.to_string(),
        notes,
    }
}

fn cluster_axis(pins: &[&FcPin], axis_x: bool) -> Vec<Vec<usize>> {
    let mut entries: Vec<(usize, f64)> = pins
        .iter()
        .enumerate()
        .map(|(index, pin)| {
            (
                index,
                if axis_x {
                    pin.local_x_mm
                } else {
                    pin.local_y_mm
                },
            )
        })
        .collect();
    entries.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut first_value = 0.0f64;
    for (index, value) in entries {
        if current.is_empty() {
            first_value = value;
            current.push(index);
        } else if (value - first_value).abs() <= FC_SKILL_PRECISION_MM_TOL {
            current.push(index);
        } else {
            clusters.push(std::mem::take(&mut current));
            first_value = value;
            current.push(index);
        }
    }
    if !current.is_empty() {
        clusters.push(current);
    }
    clusters
}

fn dominant_pitch_value(samples: &[Sample], median: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut counts: std::collections::BTreeMap<i64, usize> = std::collections::BTreeMap::new();
    for sample in samples {
        let bucket = (sample.value / 0.01).round() as i64;
        *counts.entry(bucket).or_insert(0) += 1;
    }
    let mut best_bucket: Option<(i64, usize)> = None;
    for (bucket, count) in &counts {
        match best_bucket {
            None => best_bucket = Some((*bucket, *count)),
            Some((best, best_count)) => {
                if *count > best_count || (*count == best_count && *bucket < best) {
                    best_bucket = Some((*bucket, *count));
                }
            }
        }
    }
    match best_bucket {
        Some((_, count)) if count > 1 => best_bucket.unwrap().0 as f64 * 0.01,
        _ => (median / 0.01).round() * 0.01,
    }
}

fn measure_pin_count(
    electrical: &[&FcPin],
    duplicates: &[String],
    unnamed_count: usize,
) -> FcMeasureValue {
    let count = electrical.len() as f64;
    let uncertain = !duplicates.is_empty() || unnamed_count > 0;
    let (reason_code, reason_detail) = if !duplicates.is_empty() {
        ("duplicate_pin_numbers".to_string(), duplicates.join(", "))
    } else if unnamed_count > 0 {
        ("unnamed_pin_numbers".to_string(), unnamed_count.to_string())
    } else {
        (String::new(), String::new())
    };
    FcMeasureValue {
        key: "pinCount".to_string(),
        kind: "integer".to_string(),
        unit: String::new(),
        available: true,
        uncertain,
        min: Some(count),
        max: Some(count),
        median: Some(count),
        dominant: None,
        value_text: String::new(),
        extreme_min_label: String::new(),
        extreme_max_label: String::new(),
        reason_code,
        reason_detail,
        notes: Vec::new(),
    }
}

fn measure_mount_type(mount_type: &str, has_pins: bool, symbol_type: &str) -> FcMeasureValue {
    if !has_pins {
        return unavailable_measurement(
            "mountType",
            "enum",
            "",
            "no_pins",
            "",
            Vec::new(),
        );
    }
    let uncertain = symbol_type != "package";
    FcMeasureValue {
        key: "mountType".to_string(),
        kind: "enum".to_string(),
        unit: String::new(),
        available: true,
        uncertain,
        min: None,
        max: None,
        median: None,
        dominant: None,
        value_text: mount_type.to_string(),
        extreme_min_label: String::new(),
        extreme_max_label: String::new(),
        reason_code: if uncertain {
            "non_package_symbol".to_string()
        } else {
            String::new()
        },
        reason_detail: symbol_type.to_string(),
        notes: Vec::new(),
    }
}

fn measure_pad_dimension(
    electrical: &[&FcPin],
    key: &str,
    use_width: bool,
    empty_reason_code: &str,
    empty_reason_detail: &str,
) -> FcMeasureValue {
    if electrical.is_empty() {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            empty_reason_code,
            empty_reason_detail,
            Vec::new(),
        );
    }
    let mut samples: Vec<Sample> = Vec::new();
    let mut missing = 0usize;
    for (index, pin) in electrical.iter().enumerate() {
        let value = if use_width {
            pin.pad_width_mm
        } else {
            pin.pad_height_mm
        };
        if pin.pad_valid && value.is_finite() && value > 0.0 {
            samples.push(Sample {
                value,
                label: pin_display_label(pin, index),
            });
        } else {
            missing += 1;
        }
    }
    if samples.is_empty() {
        return unavailable_measurement(key, "number", "mm", "no_valid_pads", "", Vec::new());
    }
    let uncertain = missing > 0;
    let reason_detail = if uncertain {
        missing.to_string()
    } else {
        String::new()
    };
    build_numeric_measurement(
        key,
        samples,
        None,
        uncertain,
        if uncertain {
            "partial_invalid_pads"
        } else {
            ""
        },
        &reason_detail,
        Vec::new(),
    )
}

fn measure_pitch(
    electrical: &[&FcPin],
    key: &str,
    empty_reason_code: &str,
    empty_reason_detail: &str,
) -> FcMeasureValue {
    if electrical.is_empty() {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            empty_reason_code,
            empty_reason_detail,
            Vec::new(),
        );
    }
    if electrical.len() < 2 {
        return unavailable_measurement(key, "number", "mm", "no_adjacent_pins", "0", Vec::new());
    }
    let rows = cluster_axis(electrical, false);
    let columns = cluster_axis(electrical, true);
    let mut samples: Vec<Sample> = Vec::new();
    for row in &rows {
        if row.len() < 2 {
            continue;
        }
        let mut ordered = row.clone();
        ordered.sort_by(|a, b| {
            electrical[*a]
                .local_x_mm
                .total_cmp(&electrical[*b].local_x_mm)
        });
        for pair in ordered.windows(2) {
            let a = electrical[pair[0]];
            let b = electrical[pair[1]];
            let gap = (b.local_x_mm - a.local_x_mm).abs();
            if gap > 0.01 {
                samples.push(Sample {
                    value: gap,
                    label: format!(
                        "{}-{}",
                        pin_display_label(a, pair[0]),
                        pin_display_label(b, pair[1])
                    ),
                });
            }
        }
    }
    for column in &columns {
        if column.len() < 2 {
            continue;
        }
        let mut ordered = column.clone();
        ordered.sort_by(|a, b| {
            electrical[*a]
                .local_y_mm
                .total_cmp(&electrical[*b].local_y_mm)
        });
        for pair in ordered.windows(2) {
            let a = electrical[pair[0]];
            let b = electrical[pair[1]];
            let gap = (b.local_y_mm - a.local_y_mm).abs();
            if gap > 0.01 {
                samples.push(Sample {
                    value: gap,
                    label: format!(
                        "{}-{}",
                        pin_display_label(a, pair[0]),
                        pin_display_label(b, pair[1])
                    ),
                });
            }
        }
    }
    if samples.is_empty() {
        return unavailable_measurement(key, "number", "mm", "no_adjacent_pins", "0", Vec::new());
    }
    let mut values: Vec<f64> = samples.iter().map(|sample| sample.value).collect();
    values.sort_by(|a, b| a.total_cmp(b));
    let median = median_of_sorted(&values);
    let dominant = dominant_pitch_value(&samples, median);
    let upper_limit = dominant * 3.0 + 0.05;
    let regular: Vec<Sample> = samples
        .into_iter()
        .filter(|sample| sample.value <= upper_limit)
        .collect();
    if regular.is_empty() {
        return unavailable_measurement(key, "number", "mm", "no_adjacent_pins", "0", Vec::new());
    }
    build_numeric_measurement(
        key,
        regular,
        Some(dominant),
        false,
        "",
        "",
        Vec::new(),
    )
}

fn measure_row_col_span(
    electrical: &[&FcPin],
    key: &str,
    row_span: bool,
    empty_reason_code: &str,
    empty_reason_detail: &str,
) -> FcMeasureValue {
    if electrical.is_empty() {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            empty_reason_code,
            empty_reason_detail,
            Vec::new(),
        );
    }
    let clusters = if row_span {
        cluster_axis(electrical, false)
    } else {
        cluster_axis(electrical, true)
    };
    let mut best: Option<(f64, String)> = None;
    for cluster in &clusters {
        if cluster.len() < 2 {
            continue;
        }
        let mut min_index = cluster[0];
        let mut max_index = cluster[0];
        for index in cluster.iter().copied() {
            let value = if row_span {
                electrical[index].local_x_mm
            } else {
                electrical[index].local_y_mm
            };
            let min_value = if row_span {
                electrical[min_index].local_x_mm
            } else {
                electrical[min_index].local_y_mm
            };
            let max_value = if row_span {
                electrical[max_index].local_x_mm
            } else {
                electrical[max_index].local_y_mm
            };
            if value < min_value {
                min_index = index;
            }
            if value > max_value {
                max_index = index;
            }
        }
        let span = (if row_span {
            electrical[max_index].local_x_mm - electrical[min_index].local_x_mm
        } else {
            electrical[max_index].local_y_mm - electrical[min_index].local_y_mm
        })
        .abs();
        if span <= 0.01 {
            continue;
        }
        let label = format!(
            "{}-{}",
            pin_display_label(electrical[min_index], min_index),
            pin_display_label(electrical[max_index], max_index)
        );
        if best.as_ref().map(|(value, _)| span > *value).unwrap_or(true) {
            best = Some((span, label));
        }
    }
    match best {
        Some((span, label)) => build_numeric_measurement(
            key,
            vec![Sample {
                value: span,
                label,
            }],
            None,
            false,
            "",
            "",
            Vec::new(),
        ),
        None => unavailable_measurement(
            key,
            "number",
            "mm",
            "no_adjacent_pins",
            if row_span { "row" } else { "column" },
            Vec::new(),
        ),
    }
}

fn measure_overall_span(
    electrical: &[&FcPin],
    key: &str,
    axis_x: bool,
    empty_reason_code: &str,
    empty_reason_detail: &str,
) -> FcMeasureValue {
    if electrical.is_empty() {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            empty_reason_code,
            empty_reason_detail,
            Vec::new(),
        );
    }
    let mut min_index = 0usize;
    let mut max_index = 0usize;
    let value_of = |pin: &FcPin| if axis_x { pin.local_x_mm } else { pin.local_y_mm };
    for (index, pin) in electrical.iter().enumerate() {
        if value_of(pin) < value_of(electrical[min_index]) {
            min_index = index;
        }
        if value_of(pin) > value_of(electrical[max_index]) {
            max_index = index;
        }
    }
    let span = (value_of(electrical[max_index]) - value_of(electrical[min_index])).abs();
    let label = format!(
        "{}-{}",
        pin_display_label(electrical[min_index], min_index),
        pin_display_label(electrical[max_index], max_index)
    );
    build_numeric_measurement(
        key,
        vec![Sample { value: span, label }],
        None,
        false,
        "",
        "",
        Vec::new(),
    )
}

fn measure_pad_shape(
    electrical: &[&FcPin],
    key: &str,
    empty_reason_code: &str,
    empty_reason_detail: &str,
) -> FcMeasureValue {
    if electrical.is_empty() {
        return unavailable_measurement(
            key,
            "enum",
            "",
            empty_reason_code,
            empty_reason_detail,
            Vec::new(),
        );
    }
    let mut shape_counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut invalid_labels: Vec<String> = Vec::new();
    let mut custom_labels: Vec<String> = Vec::new();
    let mut unknown_labels: Vec<String> = Vec::new();
    for (index, pin) in electrical.iter().enumerate() {
        if !pin.pad_valid || pin.pad_shape.is_empty() {
            invalid_labels.push(pin_display_label(pin, index));
            continue;
        }
        *shape_counts.entry(pin.pad_shape.clone()).or_insert(0) += 1;
        match pin.pad_shape.as_str() {
            "custom" => custom_labels.push(pin_display_label(pin, index)),
            "unknown" => unknown_labels.push(pin_display_label(pin, index)),
            _ => {}
        }
    }
    if shape_counts.is_empty() {
        return unavailable_measurement(key, "enum", "", "no_valid_pads", "", Vec::new());
    }
    let mut categories: Vec<String> = shape_counts.keys().cloned().collect();
    categories.sort();
    let value_text = categories.join(",");
    let (uncertain, reason_code, reason_detail) = if !unknown_labels.is_empty() {
        (
            true,
            "unknown_pad_shape".to_string(),
            join_limited(&unknown_labels, 8),
        )
    } else if !custom_labels.is_empty() {
        (
            true,
            "custom_pad_shape".to_string(),
            join_limited(&custom_labels, 8),
        )
    } else if !invalid_labels.is_empty() {
        (
            true,
            "partial_invalid_pads".to_string(),
            invalid_labels.len().to_string(),
        )
    } else {
        (false, String::new(), String::new())
    };
    FcMeasureValue {
        key: key.to_string(),
        kind: "enum".to_string(),
        unit: String::new(),
        available: true,
        uncertain,
        min: None,
        max: None,
        median: None,
        dominant: None,
        value_text,
        extreme_min_label: String::new(),
        extreme_max_label: String::new(),
        reason_code,
        reason_detail,
        notes: Vec::new(),
    }
}

fn measure_hole_diameter(electrical: &[&FcPin]) -> FcMeasureValue {
    if electrical.is_empty() {
        return unavailable_measurement(
            "holeDiameter",
            "number",
            "mm",
            "no_electrical_pins",
            "",
            Vec::new(),
        );
    }
    let mut through_count = 0usize;
    let mut missing = 0usize;
    let mut samples: Vec<Sample> = Vec::new();
    let mut slot_width = 0.0f64;
    let mut slot_height = 0.0f64;
    let mut slot_count = 0usize;
    for (index, pin) in electrical.iter().enumerate() {
        let is_pth = pin.is_through
            || pin.drill_diameter_mm > 0.0
            || pin.drill_width_mm > 0.0
            || pin.drill_height_mm > 0.0;
        if !is_pth {
            continue;
        }
        through_count += 1;
        let diameter = if pin.drill_diameter_mm > 0.0 {
            Some(pin.drill_diameter_mm)
        } else if pin.drill_width_mm > 0.0 && pin.drill_height_mm > 0.0 {
            Some(pin.drill_width_mm.min(pin.drill_height_mm))
        } else if pin.drill_width_mm > 0.0 {
            Some(pin.drill_width_mm)
        } else if pin.drill_height_mm > 0.0 {
            Some(pin.drill_height_mm)
        } else {
            None
        };
        let is_slot = trim_upper(&pin.hole_type).contains("SLOT")
            || (pin.drill_width_mm > 0.0
                && pin.drill_height_mm > 0.0
                && (pin.drill_width_mm - pin.drill_height_mm).abs() > 0.01);
        if is_slot {
            slot_count += 1;
            if slot_width <= 0.0 && slot_height <= 0.0 {
                slot_width = pin.drill_width_mm.max(pin.drill_diameter_mm);
                slot_height = pin.drill_height_mm;
            }
        }
        match diameter {
            Some(value) if value.is_finite() && value > 0.0 => samples.push(Sample {
                value,
                label: pin_display_label(pin, index),
            }),
            _ => missing += 1,
        }
    }
    if through_count == 0 {
        return unavailable_measurement(
            "holeDiameter",
            "number",
            "mm",
            "no_through_holes",
            "",
            Vec::new(),
        );
    }
    if samples.is_empty() {
        return unavailable_measurement("holeDiameter", "number", "mm", "no_hole_data", "", Vec::new());
    }
    let mut notes = Vec::new();
    if slot_count > 0 && slot_width > 0.0 && slot_height > 0.0 {
        let detail = if slot_count > 1 {
            format!(
                "{:.2} x {:.2} mm (x{})",
                slot_width, slot_height, slot_count
            )
        } else {
            format!("{:.2} x {:.2} mm", slot_width, slot_height)
        };
        notes.push(FcIssue {
            code: "slot_hole".to_string(),
            detail,
        });
    }
    let uncertain = missing > 0;
    let reason_detail = if uncertain {
        missing.to_string()
    } else {
        String::new()
    };
    build_numeric_measurement(
        "holeDiameter",
        samples,
        None,
        uncertain,
        if uncertain {
            "partial_missing_holes"
        } else {
            ""
        },
        &reason_detail,
        notes,
    )
}

fn analyze_pin_number_issues(electrical: &[&FcPin]) -> (Vec<String>, usize) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut unnamed = 0usize;
    for pin in electrical {
        let number = pin.number.trim();
        if number.is_empty() {
            unnamed += 1;
        } else {
            *counts.entry(number.to_string()).or_insert(0) += 1;
        }
    }
    let mut duplicates: Vec<String> = counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(number, _)| number)
        .collect();
    duplicates.sort();
    (duplicates, unnamed)
}

fn transform_local_point(dx: f64, dy: f64, rotation_deg: f64, mirrored: bool) -> (f64, f64) {
    let (ux, uy) = normalize_local_offset(dx, dy, rotation_deg);
    if mirrored {
        (-ux, uy)
    } else {
        (ux, uy)
    }
}

fn layer_side_from_name(layer: &str, fallback: &str) -> String {
    let upper = trim_upper(layer);
    if upper.ends_with("_BOTTOM") {
        "BOTTOM".to_string()
    } else if upper.ends_with("_TOP") {
        "TOP".to_string()
    } else {
        fallback.to_string()
    }
}

fn normalize_bbox_with_transform(
    raw: &FcBBox,
    origin_x: f64,
    origin_y: f64,
    rotation_deg: f64,
    mirrored: bool,
) -> Option<FcBBox> {
    if !raw.is_valid() {
        return None;
    }
    let corners = [
        (raw.min_x_mm, raw.min_y_mm),
        (raw.max_x_mm, raw.min_y_mm),
        (raw.max_x_mm, raw.max_y_mm),
        (raw.min_x_mm, raw.max_y_mm),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in corners {
        let (lx, ly) = transform_local_point(
            x - origin_x,
            y - origin_y,
            rotation_deg,
            mirrored,
        );
        min_x = min_x.min(lx);
        min_y = min_y.min(ly);
        max_x = max_x.max(lx);
        max_y = max_y.max(ly);
    }
    let bbox = FcBBox {
        min_x_mm: min_x,
        min_y_mm: min_y,
        max_x_mm: max_x,
        max_y_mm: max_y,
    };
    bbox.is_valid().then_some(bbox)
}

fn normalize_geometry_object(
    raw: &FcGeometryObject,
    origin_x: f64,
    origin_y: f64,
    rotation_deg: f64,
    mirrored: bool,
    fallback_side: &str,
    index: usize,
) -> Option<FcGeometryObject> {
    let bbox = normalize_bbox_with_transform(&raw.bbox, origin_x, origin_y, rotation_deg, mirrored)?;
    let segments: Vec<FcGeomSegment> = raw
        .segments
        .iter()
        .map(|segment| {
            let (x1, y1) = transform_local_point(
                segment.x1_mm - origin_x,
                segment.y1_mm - origin_y,
                rotation_deg,
                mirrored,
            );
            let (x2, y2) = transform_local_point(
                segment.x2_mm - origin_x,
                segment.y2_mm - origin_y,
                rotation_deg,
                mirrored,
            );
            let center = match (segment.center_x_mm, segment.center_y_mm) {
                (Some(cx), Some(cy)) => {
                    let (nx, ny) = transform_local_point(
                        cx - origin_x,
                        cy - origin_y,
                        rotation_deg,
                        mirrored,
                    );
                    (Some(nx), Some(ny))
                }
                _ => (None, None),
            };
            FcGeomSegment {
                kind: trim_lower(&segment.kind),
                x1_mm: x1,
                y1_mm: y1,
                x2_mm: x2,
                y2_mm: y2,
                width_mm: segment.width_mm.max(0.0),
                is_circle: segment.is_circle,
                center_x_mm: center.0,
                center_y_mm: center.1,
                radius_mm: segment.radius_mm.map(|value| value.abs()),
            }
        })
        .collect();
    let shape_only = segments.is_empty();
    let is_circle = !segments.is_empty()
        && (segments.len() == 1 && segments[0].is_circle
            || segments.iter().all(|segment| segment.is_circle));
    let id = if raw.id.trim().is_empty() {
        format!("geom_{}", index + 1)
    } else {
        raw.id.trim().to_string()
    };
    Some(FcGeometryObject {
        id,
        layer: trim_upper(&raw.layer),
        side: layer_side_from_name(&raw.layer, fallback_side),
        object_kind: trim_lower(if raw.object_kind.trim().is_empty() {
            "shape"
        } else {
            &raw.object_kind
        }),
        bbox,
        segments,
        segment_count: raw.segment_count.max(raw.segments.len()),
        truncated: raw.truncated,
        shape_only,
        is_circle,
    })
}

fn normalize_instance_texts(instance: &mut FcInstance) {
    let origin_x = instance.x_mm;
    let origin_y = instance.y_mm;
    let rotation = instance.rotation_deg;
    let mirrored = instance.mirrored;
    let refdes = instance.refdes.trim().to_string();
    for text in &mut instance.texts {
        let (lx, ly) = transform_local_point(
            text.x_mm - origin_x,
            text.y_mm - origin_y,
            rotation,
            mirrored,
        );
        text.x_mm = lx;
        text.y_mm = ly;
        text.rotation_deg = normalize_angle(text.rotation_deg - rotation);
        if mirrored {
            text.rotation_deg = normalize_angle(180.0 - text.rotation_deg);
        }
        text.bbox = text
            .bbox
            .as_ref()
            .and_then(|raw| normalize_bbox_with_transform(raw, origin_x, origin_y, rotation, mirrored));
        text.has_bbox = text.bbox.is_some();
        text.refdes = refdes.clone();
        text.layer = trim_upper(&text.layer);
        text.height_mm = text.height_mm.abs();
        text.line_width_mm = text.line_width_mm.abs();
        text.width_mm = text.width_mm.abs();
        text.char_space_mm = text.char_space_mm.abs();
        if !text.metrics_valid && text.height_mm > 0.0 && text.line_width_mm > 0.0 {
            text.metrics_valid = true;
        }
    }
}

fn find_pin1_index(group: &FcFootprintGroup) -> Option<usize> {
    if let Some(index) = group
        .pins
        .iter()
        .position(|pin| pin.number.trim().eq_ignore_ascii_case("1"))
    {
        return Some(index);
    }
    if let Some(index) = group
        .pins
        .iter()
        .position(|pin| pin.number.trim().eq_ignore_ascii_case("A1"))
    {
        return Some(index);
    }
    group
        .pins
        .iter()
        .position(|pin| pin.pad_class == FC_PAD_CLASS_PERIPHERAL)
}

fn active_group_side(group: &FcFootprintGroup) -> String {
    if group.representative.mirrored {
        "BOTTOM".to_string()
    } else {
        "TOP".to_string()
    }
}

fn union_bboxes<'a>(objects: impl Iterator<Item = &'a FcGeometryObject>) -> Option<FcBBox> {
    let mut union: Option<FcBBox> = None;
    for object in objects {
        if !object.bbox.is_valid() {
            continue;
        }
        union = Some(match union {
            Some(existing) => existing.union(&object.bbox),
            None => object.bbox.clone(),
        });
    }
    union
}

#[derive(Debug, Clone, Default)]
struct GeometryAnalysis {
    active_side: String,
    pin1_point: Option<(f64, f64)>,
    place_bound_bbox: Option<FcBBox>,
    assembly_bbox: Option<FcBBox>,
    marker_index: Option<usize>,
    marker_ambiguous: bool,
    marker_candidates: Vec<usize>,
    marker_missing_reason: String,
    outline_indices: Vec<usize>,
    outline_bbox: Option<FcBBox>,
    truncated: bool,
}

fn geometry_compact(object: &FcGeometryObject, scale: f64) -> bool {
    let dim = object.bbox.max_dim();
    dim > 0.0001 && dim <= (scale * 0.35).max(0.4)
}

#[derive(Debug, Clone, Default)]
struct MarkerSelector {
    id: Option<String>,
    layer: Option<String>,
    circle: Option<bool>,
    center: Option<(f64, f64)>,
}

fn parse_marker_selector(raw: &str) -> Result<MarkerSelector, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Marker selector is empty.".to_string());
    }
    let mut selector = MarkerSelector::default();
    if !trimmed.contains('=') && !trimmed.contains(';') {
        selector.id = Some(trimmed.to_string());
        return Ok(selector);
    }
    for part in trimmed.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((key, value)) = part.split_once('=') else {
            return Err(format!("Invalid marker selector part: {part}"));
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "id" => {
                if value.is_empty() || selector.id.is_some() {
                    return Err(format!("Invalid marker selector id: {part}"));
                }
                selector.id = Some(value.to_string());
            }
            "layer" => {
                if value.is_empty() || selector.layer.is_some() {
                    return Err(format!("Invalid marker selector layer: {part}"));
                }
                selector.layer = Some(trim_upper(value));
            }
            "type" => {
                if selector.circle.is_some() {
                    return Err(format!("Duplicate marker selector type: {part}"));
                }
                match value.to_ascii_lowercase().as_str() {
                    "circle" => selector.circle = Some(true),
                    "marker" => selector.circle = Some(false),
                    _ => return Err(format!("Invalid marker selector type: {part}")),
                }
            }
            "center" => {
                if selector.center.is_some() {
                    return Err(format!("Duplicate marker selector center: {part}"));
                }
                let Some((x_text, y_text)) = value.split_once(',') else {
                    return Err(format!("Invalid marker selector center: {part}"));
                };
                let x = x_text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("Invalid marker selector center: {part}"))?;
                let y = y_text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("Invalid marker selector center: {part}"))?;
                if !x.is_finite() || !y.is_finite() {
                    return Err(format!("Invalid marker selector center: {part}"));
                }
                selector.center = Some((x, y));
            }
            _ => return Err(format!("Unsupported marker selector key: {key}")),
        }
    }
    if selector.id.is_none()
        && selector.layer.is_none()
        && selector.circle.is_none()
        && selector.center.is_none()
    {
        return Err("Marker selector is empty.".to_string());
    }
    Ok(selector)
}

fn marker_matches_selector(object: &FcGeometryObject, selector: &MarkerSelector) -> bool {
    if let Some(id) = &selector.id {
        if !object.id.eq_ignore_ascii_case(id.trim()) {
            return false;
        }
    }
    if let Some(layer) = &selector.layer {
        if !object.layer.eq_ignore_ascii_case(layer.trim()) {
            return false;
        }
    }
    if let Some(circle) = selector.circle {
        if object.is_circle != circle {
            return false;
        }
    }
    if let Some((x, y)) = selector.center {
        let center = object.bbox.center();
        if ((center.0 - x).powi(2) + (center.1 - y).powi(2)).sqrt() > 0.1 {
            return false;
        }
    }
    true
}

fn geometry_near_point(object: &FcGeometryObject, point: (f64, f64), scale: f64) -> bool {
    let center = object.bbox.center();
    let distance = ((center.0 - point.0).powi(2) + (center.1 - point.1).powi(2)).sqrt();
    distance <= (scale * 0.2).max(0.8)
}

fn analyze_geometry(group: &FcFootprintGroup) -> GeometryAnalysis {
    analyze_geometry_with_selector(group, "")
}

fn analyze_geometry_with_selector(group: &FcFootprintGroup, marker_selector: &str) -> GeometryAnalysis {
    let active_side = active_group_side(group);
    let pin1_index = find_pin1_index(group);
    let pin1_point = pin1_index.map(|index| {
        let pin = &group.pins[index];
        (pin.local_x_mm, pin.local_y_mm)
    });
    let object_matches = |object: &FcGeometryObject, prefix: &str| -> bool {
        let layer = object.layer.trim().to_ascii_uppercase();
        layer == format!("{prefix}_{active_side}") && object.side == active_side
    };
    let place_indices: Vec<usize> = group
        .package_geometry
        .iter()
        .enumerate()
        .filter(|(_, object)| object_matches(object, "PACKAGE GEOMETRY/PLACE_BOUND"))
        .map(|(index, _)| index)
        .collect();
    let place_bound_bbox = union_bboxes(
        place_indices
            .iter()
            .map(|&index| &group.package_geometry[index]),
    );

    let assembly_indices: Vec<usize> = group
        .package_geometry
        .iter()
        .enumerate()
        .filter(|(_, object)| object_matches(object, "PACKAGE GEOMETRY/ASSEMBLY"))
        .map(|(index, _)| index)
        .collect();
    let assembly_bbox = if assembly_indices.is_empty() {
        None
    } else {
        let union_all = union_bboxes(
            assembly_indices
                .iter()
                .map(|&index| &group.package_geometry[index]),
        );
        match (union_all, pin1_point) {
            (Some(union), Some(pin1)) => {
                let scale = union.max_dim();
                let excluded: HashSet<usize> = assembly_indices
                    .iter()
                    .copied()
                    .filter(|&index| {
                        let object = &group.package_geometry[index];
                        geometry_compact(object, scale) && geometry_near_point(object, pin1, scale)
                    })
                    .collect();
                let remaining: Vec<usize> = assembly_indices
                    .iter()
                    .copied()
                    .filter(|index| !excluded.contains(index))
                    .collect();
                if remaining.is_empty() {
                    Some(union)
                } else {
                    union_bboxes(remaining.iter().map(|&index| &group.package_geometry[index]))
                }
            }
            (Some(union), None) => Some(union),
            (None, _) => None,
        }
    };

    let silk_indices: Vec<usize> = group
        .package_geometry
        .iter()
        .enumerate()
        .filter(|(_, object)| object_matches(object, "PACKAGE GEOMETRY/SILKSCREEN"))
        .map(|(index, _)| index)
        .collect();
    let silk_exists = !silk_indices.is_empty();
    let silk_union_bbox = union_bboxes(
        silk_indices
            .iter()
            .map(|&index| &group.package_geometry[index]),
    );
    let mut marker_index: Option<usize> = None;
    let mut marker_ambiguous = false;
    let mut marker_candidates: Vec<usize> = Vec::new();
    let mut marker_missing_reason = String::new();
    let selector_text = marker_selector.trim();
    if !selector_text.is_empty() {
        if silk_indices.is_empty() {
            marker_missing_reason = "no_silkscreen".to_string();
        } else {
            match parse_marker_selector(selector_text) {
                Ok(selector) => {
                    let matches: Vec<usize> = silk_indices
                        .iter()
                        .copied()
                        .filter(|&index| {
                            marker_matches_selector(&group.package_geometry[index], &selector)
                        })
                        .collect();
                    if matches.len() == 1 {
                        marker_index = Some(matches[0]);
                    } else if matches.len() > 1 {
                        marker_ambiguous = true;
                        marker_candidates = matches;
                    } else {
                        marker_missing_reason = "selector_unmatched".to_string();
                    }
                }
                Err(_) => {
                    marker_missing_reason = "selector_unmatched".to_string();
                }
            }
        }
    } else if !silk_exists {
        marker_missing_reason = "no_silkscreen".to_string();
    } else if let (Some(pin1), Some(union)) = (pin1_point, silk_union_bbox.clone()) {
        let scale = union.max_dim();
        let circles: Vec<usize> = silk_indices
            .iter()
            .copied()
            .filter(|&index| {
                let object = &group.package_geometry[index];
                object.is_circle
                    && geometry_compact(object, scale)
                    && geometry_near_point(object, pin1, scale)
            })
            .collect();
        if circles.len() == 1 {
            marker_index = Some(circles[0]);
        } else if circles.len() > 1 {
            marker_ambiguous = true;
            marker_candidates = circles;
        } else {
            let compact: Vec<usize> = silk_indices
                .iter()
                .copied()
                .filter(|&index| {
                    let object = &group.package_geometry[index];
                    geometry_compact(object, scale)
                        && geometry_near_point(object, pin1, scale)
                })
                .collect();
            if compact.len() == 1 {
                marker_index = Some(compact[0]);
            } else if compact.len() > 1 {
                marker_ambiguous = true;
                marker_candidates = compact;
            }
        }
    } else {
        marker_missing_reason = "pin1_unavailable".to_string();
    }
    let excluded_marker: HashSet<usize> = if let Some(index) = marker_index {
        HashSet::from([index])
    } else if marker_ambiguous {
        marker_candidates.iter().copied().collect()
    } else {
        HashSet::new()
    };
    let outline_indices: Vec<usize> = silk_indices
        .iter()
        .copied()
        .filter(|index| !excluded_marker.contains(index))
        .collect();
    let outline_bbox = union_bboxes(
        outline_indices
            .iter()
            .map(|&index| &group.package_geometry[index]),
    );
    let truncated = group.package_geometry.iter().any(|object| object.truncated);
    GeometryAnalysis {
        active_side,
        pin1_point,
        place_bound_bbox,
        assembly_bbox,
        marker_index,
        marker_ambiguous,
        marker_candidates,
        marker_missing_reason,
        outline_indices,
        outline_bbox,
        truncated,
    }
}

fn role_entries<'a>(pins: &'a [FcPin], class: &str) -> Vec<(usize, &'a FcPin)> {
    pins.iter()
        .enumerate()
        .filter(|(_, pin)| pin.pad_class == class)
        .collect()
}

fn filter_role_entries<'a>(
    entries: Vec<(usize, &'a FcPin)>,
    selectors: &[String],
) -> Vec<(usize, &'a FcPin)> {
    if selectors.is_empty() {
        return entries;
    }
    let set = pin_selector_set(selectors);
    entries
        .into_iter()
        .filter(|(index, pin)| pin_matches_selector(&set, pin, *index))
        .collect()
}

fn build_count_measurement(key: &str, count: usize) -> FcMeasureValue {
    let value = count as f64;
    FcMeasureValue {
        key: key.to_string(),
        kind: "integer".to_string(),
        unit: String::new(),
        available: true,
        uncertain: false,
        min: Some(value),
        max: Some(value),
        median: Some(value),
        dominant: None,
        value_text: String::new(),
        extreme_min_label: String::new(),
        extreme_max_label: String::new(),
        reason_code: String::new(),
        reason_detail: String::new(),
        notes: Vec::new(),
    }
}

fn build_boolean_measurement(
    key: &str,
    measured: bool,
    available: bool,
    uncertain: bool,
    reason_code: &str,
    reason_detail: &str,
) -> FcMeasureValue {
    FcMeasureValue {
        key: key.to_string(),
        kind: "boolean".to_string(),
        unit: String::new(),
        available,
        uncertain,
        min: None,
        max: None,
        median: None,
        dominant: None,
        value_text: if available {
            if measured { "true" } else { "false" }.to_string()
        } else {
            String::new()
        },
        extreme_min_label: String::new(),
        extreme_max_label: String::new(),
        reason_code: reason_code.to_string(),
        reason_detail: reason_detail.to_string(),
        notes: Vec::new(),
    }
}

fn build_enum_text_measurement(
    key: &str,
    value_text: String,
    available: bool,
    uncertain: bool,
    reason_code: &str,
    reason_detail: &str,
) -> FcMeasureValue {
    FcMeasureValue {
        key: key.to_string(),
        kind: "enum".to_string(),
        unit: String::new(),
        available,
        uncertain,
        min: None,
        max: None,
        median: None,
        dominant: None,
        value_text,
        extreme_min_label: String::new(),
        extreme_max_label: String::new(),
        reason_code: reason_code.to_string(),
        reason_detail: reason_detail.to_string(),
        notes: Vec::new(),
    }
}

fn measure_role_numeric_entries(entries: &[(usize, &FcPin)], key: &str) -> FcMeasureValue {
    match key {
        "locatingHoleCount" | "mechanicalPinCount" => {
            return build_count_measurement(key, entries.len());
        }
        _ => {}
    }
    let empty_reason = match key {
        "locatingHoleDiameter"
        | "locatingHoleSlotLength"
        | "locatingHoleSlotWidth"
        | "locatingHoleCount" => "no_locating_holes",
        _ => "no_mechanical_pins",
    };
    if entries.is_empty() {
        return unavailable_measurement(key, "number", "mm", empty_reason, "", Vec::new());
    }
    if matches!(
        key,
        "locatingHoleDiameter" | "locatingHoleSlotLength" | "locatingHoleSlotWidth"
    ) {
        let mut samples: Vec<Sample> = Vec::new();
        let mut skipped = 0usize;
        for (index, pin) in entries {
            let dw = pin.drill_width_mm;
            let dh = pin.drill_height_mm;
            let hole_type = trim_upper(&pin.hole_type);
            let is_slot = hole_type.contains("SLOT")
                || (dw > 0.0 && dh > 0.0 && (dw - dh).abs() > 0.01);
            let label = pin_display_label(pin, *index);
            match key {
                "locatingHoleDiameter" => {
                    if is_slot {
                        skipped += 1;
                        continue;
                    }
                    let value = if pin.drill_diameter_mm > 0.0 {
                        Some(pin.drill_diameter_mm)
                    } else if dw > 0.0 && dh > 0.0 && (dw - dh).abs() <= 0.01 {
                        Some((dw + dh) / 2.0)
                    } else if dw > 0.0 {
                        Some(dw)
                    } else {
                        None
                    };
                    match value {
                        Some(value) if value.is_finite() && value > 0.0 => {
                            samples.push(Sample { value, label })
                        }
                        _ => skipped += 1,
                    }
                }
                "locatingHoleSlotLength" => {
                    if !is_slot || dw <= 0.0 || dh <= 0.0 {
                        skipped += 1;
                        continue;
                    }
                    samples.push(Sample {
                        value: dw.max(dh),
                        label,
                    });
                }
                "locatingHoleSlotWidth" => {
                    if !is_slot || dw <= 0.0 || dh <= 0.0 {
                        skipped += 1;
                        continue;
                    }
                    samples.push(Sample {
                        value: dw.min(dh),
                        label,
                    });
                }
                _ => {}
            }
        }
        if samples.is_empty() {
            let code = if skipped > 0 {
                match key {
                    "locatingHoleDiameter" => "no_locating_hole_diameter",
                    _ => "no_locating_hole_slots",
                }
            } else {
                empty_reason
            };
            return unavailable_measurement(key, "number", "mm", code, "", Vec::new());
        }
        let uncertain = skipped > 0;
        let skipped_text = skipped.to_string();
        return build_numeric_measurement(
            key,
            samples,
            None,
            uncertain,
            if uncertain { "measurement_uncertain" } else { "" },
            if uncertain { skipped_text.as_str() } else { "" },
            Vec::new(),
        );
    }
    let mut samples: Vec<Sample> = Vec::new();
    let mut missing = 0usize;
    for (index, pin) in entries {
        let label = pin_display_label(pin, *index);
        let value = match key {
            "mechanicalPinWidth" => {
                if pin.pad_valid && pin.pad_width_mm > 0.0 {
                    Some(pin.pad_width_mm)
                } else {
                    None
                }
            }
            "mechanicalPinHeight" => {
                if pin.pad_valid && pin.pad_height_mm > 0.0 {
                    Some(pin.pad_height_mm)
                } else {
                    None
                }
            }
            "mechanicalPinDiameter" => {
                if pin.pad_shape == "circle" && pin.pad_width_mm > 0.0 {
                    Some(pin.pad_width_mm)
                } else if pin.drill_diameter_mm > 0.0 {
                    Some(pin.drill_diameter_mm)
                } else if pin.pad_valid
                    && pin.pad_width_mm > 0.0
                    && pin.pad_height_mm > 0.0
                    && (pin.pad_width_mm - pin.pad_height_mm).abs() <= 0.02
                {
                    Some(pin.pad_width_mm)
                } else {
                    None
                }
            }
            _ => None,
        };
        match value {
            Some(number) if number.is_finite() && number > 0.0 => {
                samples.push(Sample { value: number, label })
            }
            _ => missing += 1,
        }
    }
    if samples.is_empty() {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            if key == "mechanicalPinDiameter" {
                "no_mechanical_pin_diameter"
            } else {
                "no_valid_pads"
            },
            "",
            Vec::new(),
        );
    }
    let uncertain = missing > 0;
    let missing_text = missing.to_string();
    build_numeric_measurement(
        key,
        samples,
        None,
        uncertain,
        if uncertain { "measurement_uncertain" } else { "" },
        if uncertain { missing_text.as_str() } else { "" },
        Vec::new(),
    )
}

fn measure_mechanical_shape_entries(entries: &[(usize, &FcPin)]) -> FcMeasureValue {
    if entries.is_empty() {
        return unavailable_measurement(
            "mechanicalPinShape",
            "enum",
            "",
            "no_mechanical_pins",
            "",
            Vec::new(),
        );
    }
    let mut shape_counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut invalid_labels: Vec<String> = Vec::new();
    let mut custom_labels: Vec<String> = Vec::new();
    let mut unknown_labels: Vec<String> = Vec::new();
    for (index, pin) in entries {
        if !pin.pad_valid || pin.pad_shape.is_empty() {
            invalid_labels.push(pin_display_label(pin, *index));
            continue;
        }
        *shape_counts.entry(pin.pad_shape.clone()).or_insert(0) += 1;
        match pin.pad_shape.as_str() {
            "custom" => custom_labels.push(pin_display_label(pin, *index)),
            "unknown" => unknown_labels.push(pin_display_label(pin, *index)),
            _ => {}
        }
    }
    if shape_counts.is_empty() {
        return unavailable_measurement(
            "mechanicalPinShape",
            "enum",
            "",
            "no_valid_pads",
            "",
            Vec::new(),
        );
    }
    let mut categories: Vec<String> = shape_counts.keys().cloned().collect();
    categories.sort();
    let (uncertain, reason_code, reason_detail) = if !unknown_labels.is_empty() {
        (
            true,
            "unknown_pad_shape".to_string(),
            join_limited(&unknown_labels, 8),
        )
    } else if !custom_labels.is_empty() {
        (
            true,
            "custom_pad_shape".to_string(),
            join_limited(&custom_labels, 8),
        )
    } else if !invalid_labels.is_empty() {
        (
            true,
            "partial_invalid_pads".to_string(),
            invalid_labels.len().to_string(),
        )
    } else {
        (false, String::new(), String::new())
    };
    build_enum_text_measurement(
        "mechanicalPinShape",
        categories.join(","),
        true,
        uncertain,
        &reason_code,
        &reason_detail,
    )
}

fn measure_slot_dimension_entries(entries: &[(usize, &FcPin)], key: &str) -> FcMeasureValue {
    if entries.is_empty() {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            "no_electrical_pins",
            "",
            Vec::new(),
        );
    }
    let mut samples: Vec<Sample> = Vec::new();
    for (index, pin) in entries {
        let dw = pin.drill_width_mm;
        let dh = pin.drill_height_mm;
        let is_slot = trim_upper(&pin.hole_type).contains("SLOT")
            || (dw > 0.0 && dh > 0.0 && (dw - dh).abs() > 0.01);
        if !is_slot || dw <= 0.0 || dh <= 0.0 {
            continue;
        }
        let value = if key == "slotLength" {
            dw.max(dh)
        } else {
            dw.min(dh)
        };
        if value.is_finite() && value > 0.0 {
            samples.push(Sample {
                value,
                label: pin_display_label(pin, *index),
            });
        }
    }
    if samples.is_empty() {
        return unavailable_measurement(key, "number", "mm", "no_slot_holes", "", Vec::new());
    }
    build_numeric_measurement(key, samples, None, false, "", "", Vec::new())
}

fn pad_axis_half_extents(pin: &FcPin) -> Option<(f64, f64)> {
    if !pin.pad_valid || pin.pad_width_mm <= 0.0 || pin.pad_height_mm <= 0.0 {
        return None;
    }
    let radians = pin.local_rotation_deg.to_radians();
    let cos_v = radians.cos().abs();
    let sin_v = radians.sin().abs();
    Some((
        (pin.pad_width_mm * cos_v + pin.pad_height_mm * sin_v) / 2.0,
        (pin.pad_width_mm * sin_v + pin.pad_height_mm * cos_v) / 2.0,
    ))
}

fn cluster_entries_axis(entries: &[(usize, &FcPin)], axis_x: bool, tolerance: f64) -> Vec<Vec<usize>> {
    let mut indexed: Vec<(usize, f64)> = entries
        .iter()
        .enumerate()
        .map(|(position, (_, pin))| {
            (
                position,
                if axis_x {
                    pin.local_x_mm
                } else {
                    pin.local_y_mm
                },
            )
        })
        .collect();
    indexed.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut first_value = 0.0f64;
    for (position, value) in indexed {
        if current.is_empty() {
            first_value = value;
            current.push(position);
        } else if (value - first_value).abs() <= tolerance {
            current.push(position);
        } else {
            clusters.push(std::mem::take(&mut current));
            first_value = value;
            current.push(position);
        }
    }
    if !current.is_empty() {
        clusters.push(current);
    }
    clusters
}

fn measure_pad_edge_gap_entries(peripheral: &[(usize, &FcPin)]) -> FcMeasureValue {
    if peripheral.is_empty() {
        return unavailable_measurement(
            "padEdgeGap",
            "number",
            "mm",
            "no_peripheral_pads",
            "",
            Vec::new(),
        );
    }
    let rows = cluster_entries_axis(peripheral, false, 0.05);
    let columns = cluster_entries_axis(peripheral, true, 0.05);
    let mut samples: Vec<Sample> = Vec::new();
    for row in &rows {
        if row.len() < 2 {
            continue;
        }
        let mut ordered = row.clone();
        ordered.sort_by(|a, b| {
            peripheral[*a].1.local_x_mm.total_cmp(&peripheral[*b].1.local_x_mm)
        });
        for pair in ordered.windows(2) {
            let (ia, pin_a) = peripheral[pair[0]];
            let (ib, pin_b) = peripheral[pair[1]];
            let center_gap = (pin_b.local_x_mm - pin_a.local_x_mm).abs();
            if center_gap <= 0.01 {
                continue;
            }
            let (Some((ha, _)), Some((hb, _))) =
                (pad_axis_half_extents(pin_a), pad_axis_half_extents(pin_b))
            else {
                continue;
            };
            samples.push(Sample {
                value: center_gap - ha - hb,
                label: format!(
                    "{}-{}",
                    pin_display_label(pin_a, ia),
                    pin_display_label(pin_b, ib)
                ),
            });
        }
    }
    for column in &columns {
        if column.len() < 2 {
            continue;
        }
        let mut ordered = column.clone();
        ordered.sort_by(|a, b| {
            peripheral[*a].1.local_y_mm.total_cmp(&peripheral[*b].1.local_y_mm)
        });
        for pair in ordered.windows(2) {
            let (ia, pin_a) = peripheral[pair[0]];
            let (ib, pin_b) = peripheral[pair[1]];
            let center_gap = (pin_b.local_y_mm - pin_a.local_y_mm).abs();
            if center_gap <= 0.01 {
                continue;
            }
            let (Some((_, ha)), Some((_, hb))) =
                (pad_axis_half_extents(pin_a), pad_axis_half_extents(pin_b))
            else {
                continue;
            };
            samples.push(Sample {
                value: center_gap - ha - hb,
                label: format!(
                    "{}-{}",
                    pin_display_label(pin_a, ia),
                    pin_display_label(pin_b, ib)
                ),
            });
        }
    }
    if samples.is_empty() {
        return unavailable_measurement(
            "padEdgeGap",
            "number",
            "mm",
            "no_adjacent_pins",
            "",
            Vec::new(),
        );
    }
    let mut values: Vec<f64> = samples.iter().map(|sample| sample.value).collect();
    values.sort_by(|a, b| a.total_cmp(b));
    let median = median_of_sorted(&values);
    let dominant = dominant_pitch_value(&samples, median);
    let upper = dominant.max(0.0) * 3.0 + 0.05;
    let regular: Vec<Sample> = samples
        .into_iter()
        .filter(|sample| sample.value <= upper)
        .collect();
    if regular.is_empty() {
        return unavailable_measurement(
            "padEdgeGap",
            "number",
            "mm",
            "no_adjacent_pins",
            "",
            Vec::new(),
        );
    }
    build_numeric_measurement("padEdgeGap", regular, Some(dominant), false, "", "", Vec::new())
}

type Pt = (f64, f64);

fn rotate_polygon(points: &[Pt], angle_deg: f64) -> Vec<Pt> {
    let radians = angle_deg.to_radians();
    let cos_v = radians.cos();
    let sin_v = radians.sin();
    points
        .iter()
        .map(|(x, y)| (x * cos_v - y * sin_v, x * sin_v + y * cos_v))
        .collect()
}

fn rect_polygon(width: f64, height: f64) -> Vec<Pt> {
    let hw = width / 2.0;
    let hh = height / 2.0;
    vec![(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
}

fn ellipse_polygon(width: f64, height: f64, segments: usize) -> Vec<Pt> {
    let rx = width / 2.0;
    let ry = height / 2.0;
    (0..segments)
        .map(|index| {
            let angle = index as f64 / segments as f64 * std::f64::consts::TAU;
            (rx * angle.cos(), ry * angle.sin())
        })
        .collect()
}

fn pad_polygon(pin: &FcPin) -> Option<Vec<Pt>> {
    if !pin.pad_valid || pin.pad_width_mm <= 0.0 || pin.pad_height_mm <= 0.0 {
        return None;
    }
    let base = if pin.pad_shape == "circle" {
        ellipse_polygon(pin.pad_width_mm, pin.pad_height_mm, 16)
    } else {
        rect_polygon(pin.pad_width_mm, pin.pad_height_mm)
    };
    let rotated = rotate_polygon(&base, pin.local_rotation_deg);
    Some(
        rotated
            .into_iter()
            .map(|(x, y)| (x + pin.local_x_mm, y + pin.local_y_mm))
            .collect(),
    )
}

fn pad_polygons(group: &FcFootprintGroup) -> Vec<(String, Vec<Pt>)> {
    group
        .pins
        .iter()
        .enumerate()
        .filter_map(|(index, pin)| {
            pad_polygon(pin).map(|poly| (pin_display_label(pin, index), poly))
        })
        .collect()
}

fn bbox_polygon(bbox: &FcBBox) -> Vec<Pt> {
    vec![
        (bbox.min_x_mm, bbox.min_y_mm),
        (bbox.max_x_mm, bbox.min_y_mm),
        (bbox.max_x_mm, bbox.max_y_mm),
        (bbox.min_x_mm, bbox.max_y_mm),
    ]
}

fn point_in_polygon(point: Pt, polygon: &[Pt]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let (xi, yi) = polygon[i];
        let (xj, yj) = polygon[j];
        if (yi > point.1) != (yj > point.1) {
            let cross_x = (xj - xi) * (point.1 - yi) / (yj - yi) + xi;
            if point.0 < cross_x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn orient(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn segments_intersect(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    if o1.signum() != o2.signum() && o3.signum() != o4.signum() {
        return true;
    }
    let eps = 1e-9;
    let on_segment = |p: Pt, q: Pt, r: Pt| -> bool {
        q.0 >= p.0.min(r.0) - eps
            && q.0 <= p.0.max(r.0) + eps
            && q.1 >= p.1.min(r.1) - eps
            && q.1 <= p.1.max(r.1) + eps
    };
    (o1.abs() < eps && on_segment(a, c, b))
        || (o2.abs() < eps && on_segment(a, d, b))
        || (o3.abs() < eps && on_segment(c, a, d))
        || (o4.abs() < eps && on_segment(c, b, d))
}

fn point_segment_distance(point: Pt, a: Pt, b: Pt) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let length_sq = dx * dx + dy * dy;
    if length_sq <= 1e-18 {
        return ((point.0 - a.0).powi(2) + (point.1 - a.1).powi(2)).sqrt();
    }
    let t = (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / length_sq).clamp(0.0, 1.0);
    let px = a.0 + t * dx;
    let py = a.1 + t * dy;
    ((point.0 - px).powi(2) + (point.1 - py).powi(2)).sqrt()
}

fn polygon_distance(a: &[Pt], b: &[Pt]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a.iter().any(|&point| point_in_polygon(point, b))
        || b.iter().any(|&point| point_in_polygon(point, a))
    {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for i in 0..a.len() {
        let a1 = a[i];
        let a2 = a[(i + 1) % a.len()];
        for j in 0..b.len() {
            let b1 = b[j];
            let b2 = b[(j + 1) % b.len()];
            if segments_intersect(a1, a2, b1, b2) {
                return 0.0;
            }
            best = best
                .min(point_segment_distance(a1, b1, b2))
                .min(point_segment_distance(a2, b1, b2))
                .min(point_segment_distance(b1, a1, a2))
                .min(point_segment_distance(b2, a1, a2));
        }
    }
    if best.is_finite() {
        best.max(0.0)
    } else {
        0.0
    }
}

fn segment_polygon_distance(a: Pt, b: Pt, polygon: &[Pt]) -> f64 {
    if polygon.is_empty() {
        return 0.0;
    }
    if point_in_polygon(a, polygon) || point_in_polygon(b, polygon) {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for i in 0..polygon.len() {
        let c = polygon[i];
        let d = polygon[(i + 1) % polygon.len()];
        if segments_intersect(a, b, c, d) {
            return 0.0;
        }
        best = best
            .min(point_segment_distance(a, c, d))
            .min(point_segment_distance(b, c, d))
            .min(point_segment_distance(c, a, b))
            .min(point_segment_distance(d, a, b));
    }
    best.max(0.0)
}

fn circle_polygon_distance(center: Pt, radius: f64, polygon: &[Pt]) -> f64 {
    if polygon.is_empty() {
        return 0.0;
    }
    if point_in_polygon(center, polygon) {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for i in 0..polygon.len() {
        let c = polygon[i];
        let d = polygon[(i + 1) % polygon.len()];
        best = best
            .min(point_segment_distance(center, c, d))
            .min(((center.0 - c.0).powi(2) + (center.1 - c.1).powi(2)).sqrt());
    }
    (best - radius.max(0.0)).max(0.0)
}

fn circle_segment_geometry(segment: &FcGeomSegment, object: &FcGeometryObject) -> (Pt, f64) {
    let center = match (segment.center_x_mm, segment.center_y_mm) {
        (Some(x), Some(y)) => (x, y),
        _ => object.bbox.center(),
    };
    let radius = segment
        .radius_mm
        .filter(|value| *value > 0.0)
        .unwrap_or_else(|| object.bbox.max_dim() / 2.0);
    (center, radius + segment.width_mm.max(0.0) / 2.0)
}

fn geometry_clearance_to_pads(
    group: &FcFootprintGroup,
    indices: &[usize],
) -> Result<(f64, String, bool, Vec<FcIssue>), (String, String)> {
    let pads = pad_polygons(group);
    if pads.is_empty() {
        return Err(("no_valid_pads".to_string(), String::new()));
    }
    if indices.is_empty() {
        return Err(("no_geometry".to_string(), String::new()));
    }
    let mut best: Option<(f64, String)> = None;
    let mut uncertain = false;
    let mut notes: Vec<FcIssue> = Vec::new();
    for &index in indices {
        let Some(object) = group.package_geometry.get(index) else {
            continue;
        };
        if object.truncated {
            uncertain = true;
            notes.push(FcIssue {
                code: "measurement_uncertain".to_string(),
                detail: "geometry_truncated".to_string(),
            });
        }
        for (pad_label, pad_poly) in &pads {
            let mut object_best = f64::INFINITY;
            if object.is_circle {
                let center = object.bbox.center();
                let radius = object.bbox.max_dim() / 2.0;
                object_best = object_best.min(circle_polygon_distance(center, radius, pad_poly));
            } else if !object.segments.is_empty() {
                for segment in &object.segments {
                    let distance = if segment.is_circle {
                        let (center, radius) = circle_segment_geometry(segment, object);
                        circle_polygon_distance(center, radius, pad_poly)
                    } else {
                        let approximate = trim_lower(&segment.kind) == "arc";
                        if approximate {
                            uncertain = true;
                        }
                        let raw = segment_polygon_distance(
                            (segment.x1_mm, segment.y1_mm),
                            (segment.x2_mm, segment.y2_mm),
                            pad_poly,
                        );
                        (raw - segment.width_mm.max(0.0) / 2.0).max(0.0)
                    };
                    object_best = object_best.min(distance);
                }
            } else {
                let poly = bbox_polygon(&object.bbox);
                object_best = object_best.min(polygon_distance(&poly, pad_poly));
            }
            let label = format!("{} -> {}", object.id, pad_label);
            if best.as_ref().map(|(value, _)| object_best < *value).unwrap_or(true) {
                best = Some((object_best, label));
            }
        }
    }
    let Some((distance, label)) = best else {
        return Err(("no_geometry".to_string(), String::new()));
    };
    Ok((distance, label, uncertain, notes))
}

fn measure_exposed_pad_gap(pins: &[FcPin]) -> FcMeasureValue {
    let exposed = role_entries(pins, FC_PAD_CLASS_EXPOSED);
    let peripheral = role_entries(pins, FC_PAD_CLASS_PERIPHERAL);
    if exposed.is_empty() {
        return unavailable_measurement(
            "exposedPadGap",
            "number",
            "mm",
            "no_exposed_pads",
            "",
            Vec::new(),
        );
    }
    if peripheral.is_empty() {
        return unavailable_measurement(
            "exposedPadGap",
            "number",
            "mm",
            "no_peripheral_pads",
            "",
            Vec::new(),
        );
    }
    let peripheral_polys: Vec<(String, Vec<Pt>)> = peripheral
        .iter()
        .filter_map(|(index, pin)| {
            pad_polygon(pin).map(|poly| (pin_display_label(pin, *index), poly))
        })
        .collect();
    if peripheral_polys.is_empty() {
        return unavailable_measurement(
            "exposedPadGap",
            "number",
            "mm",
            "no_valid_pads",
            "",
            Vec::new(),
        );
    }
    let mut samples: Vec<Sample> = Vec::new();
    for (index, pin) in &exposed {
        let Some(exposed_poly) = pad_polygon(pin) else {
            continue;
        };
        let mut best: Option<(f64, String)> = None;
        for (pad_label, pad_poly) in &peripheral_polys {
            let distance = polygon_distance(&exposed_poly, pad_poly);
            if best.as_ref().map(|(value, _)| distance < *value).unwrap_or(true) {
                best = Some((distance, pad_label.clone()));
            }
        }
        if let Some((distance, nearest)) = best {
            samples.push(Sample {
                value: distance,
                label: format!(
                    "{} nearest {}",
                    pin_display_label(pin, *index),
                    nearest
                ),
            });
        }
    }
    if samples.is_empty() {
        return unavailable_measurement(
            "exposedPadGap",
            "number",
            "mm",
            "no_valid_pads",
            "",
            Vec::new(),
        );
    }
    build_numeric_measurement("exposedPadGap", samples, None, false, "", "", Vec::new())
}

fn measure_pin_role_and_slot_values(pins: &[FcPin]) -> Vec<FcMeasureValue> {
    let electrical = role_entries(pins, FC_PAD_CLASS_PERIPHERAL)
        .into_iter()
        .chain(role_entries(pins, FC_PAD_CLASS_EXPOSED))
        .collect::<Vec<_>>();
    let locating = role_entries(pins, FC_PAD_CLASS_LOCATING_HOLE);
    let mechanical = role_entries(pins, FC_PAD_CLASS_MECHANICAL);
    let peripheral = role_entries(pins, FC_PAD_CLASS_PERIPHERAL);
    vec![
        measure_slot_dimension_entries(&electrical, "slotLength"),
        measure_slot_dimension_entries(&electrical, "slotWidth"),
        measure_pad_edge_gap_entries(&peripheral),
        measure_exposed_pad_gap(pins),
        measure_role_numeric_entries(&locating, "locatingHoleCount"),
        measure_role_numeric_entries(&locating, "locatingHoleDiameter"),
        measure_role_numeric_entries(&locating, "locatingHoleSlotLength"),
        measure_role_numeric_entries(&locating, "locatingHoleSlotWidth"),
        measure_role_numeric_entries(&mechanical, "mechanicalPinCount"),
        measure_role_numeric_entries(&mechanical, "mechanicalPinWidth"),
        measure_role_numeric_entries(&mechanical, "mechanicalPinHeight"),
        measure_role_numeric_entries(&mechanical, "mechanicalPinDiameter"),
        measure_mechanical_shape_entries(&mechanical),
    ]
}

fn measure_geometry_values_with_selector(
    group: &FcFootprintGroup,
    marker_selector: &str,
) -> Vec<FcMeasureValue> {
    let analysis = analyze_geometry_with_selector(group, marker_selector);
    let mut values: Vec<FcMeasureValue> = Vec::new();
    let place_present = analysis.place_bound_bbox.is_some();
    values.push(build_boolean_measurement(
        "placeBoundPresent",
        place_present,
        true,
        false,
        "",
        "",
    ));
    match &analysis.place_bound_bbox {
        Some(bbox) => {
            values.push(build_numeric_measurement(
                "placeBoundWidth",
                vec![Sample {
                    value: bbox.width(),
                    label: "place_bound".to_string(),
                }],
                None,
                false,
                "",
                "",
                Vec::new(),
            ));
            values.push(build_numeric_measurement(
                "placeBoundHeight",
                vec![Sample {
                    value: bbox.height(),
                    label: "place_bound".to_string(),
                }],
                None,
                false,
                "",
                "",
                Vec::new(),
            ));
        }
        None => {
            values.push(unavailable_measurement(
                "placeBoundWidth",
                "number",
                "mm",
                "missing_geometry",
                "place_bound",
                Vec::new(),
            ));
            values.push(unavailable_measurement(
                "placeBoundHeight",
                "number",
                "mm",
                "missing_geometry",
                "place_bound",
                Vec::new(),
            ));
        }
    }
    let assembly_present = analysis.assembly_bbox.is_some();
    values.push(build_boolean_measurement(
        "assemblyBodyPresent",
        assembly_present,
        true,
        false,
        "",
        "",
    ));
    match &analysis.assembly_bbox {
        Some(bbox) => {
            values.push(build_numeric_measurement(
                "assemblyBodyWidth",
                vec![Sample {
                    value: bbox.width(),
                    label: "assembly_body".to_string(),
                }],
                None,
                false,
                "",
                "",
                Vec::new(),
            ));
            values.push(build_numeric_measurement(
                "assemblyBodyHeight",
                vec![Sample {
                    value: bbox.height(),
                    label: "assembly_body".to_string(),
                }],
                None,
                false,
                "",
                "",
                Vec::new(),
            ));
        }
        None => {
            values.push(unavailable_measurement(
                "assemblyBodyWidth",
                "number",
                "mm",
                "missing_geometry",
                "assembly_body",
                Vec::new(),
            ));
            values.push(unavailable_measurement(
                "assemblyBodyHeight",
                "number",
                "mm",
                "missing_geometry",
                "assembly_body",
                Vec::new(),
            ));
        }
    }

    let outline_present = !analysis.outline_indices.is_empty();
    values.push(build_boolean_measurement(
        "silkOutlinePresent",
        outline_present,
        true,
        analysis.truncated,
        if analysis.truncated {
            "measurement_uncertain"
        } else {
            ""
        },
        "geometry_truncated",
    ));
    let mut width_samples: Vec<Sample> = Vec::new();
    let mut missing_widths = 0usize;
    let mut shape_only_outline = false;
    for &index in &analysis.outline_indices {
        let object = &group.package_geometry[index];
        if object.shape_only {
            shape_only_outline = true;
            continue;
        }
        for (segment_index, segment) in object.segments.iter().enumerate() {
            if segment.width_mm > 0.0001 {
                width_samples.push(Sample {
                    value: segment.width_mm,
                    label: format!("{}#{}", object.id, segment_index + 1),
                });
            } else {
                missing_widths += 1;
            }
        }
    }
    if width_samples.is_empty() {
        let reason = if outline_present {
            "no_line_width"
        } else {
            "no_silkscreen_outline"
        };
        values.push(unavailable_measurement(
            "silkOutlineLineWidth",
            "number",
            "mm",
            reason,
            "",
            Vec::new(),
        ));
    } else {
        let uncertain = analysis.truncated || missing_widths > 0 || shape_only_outline;
        values.push(build_numeric_measurement(
            "silkOutlineLineWidth",
            width_samples,
            None,
            uncertain,
            if uncertain { "measurement_uncertain" } else { "" },
            if uncertain {
                "partial_line_width"
            } else {
                ""
            },
            Vec::new(),
        ));
    }
    match &analysis.outline_bbox {
        Some(bbox) => {
            values.push(build_numeric_measurement(
                "silkOutlineWidth",
                vec![Sample {
                    value: bbox.width(),
                    label: "silk_outline".to_string(),
                }],
                None,
                analysis.truncated,
                if analysis.truncated {
                    "measurement_uncertain"
                } else {
                    ""
                },
                "geometry_truncated",
                Vec::new(),
            ));
            values.push(build_numeric_measurement(
                "silkOutlineHeight",
                vec![Sample {
                    value: bbox.height(),
                    label: "silk_outline".to_string(),
                }],
                None,
                analysis.truncated,
                if analysis.truncated {
                    "measurement_uncertain"
                } else {
                    ""
                },
                "geometry_truncated",
                Vec::new(),
            ));
        }
        None => {
            values.push(unavailable_measurement(
                "silkOutlineWidth",
                "number",
                "mm",
                "missing_geometry",
                "silk_outline",
                Vec::new(),
            ));
            values.push(unavailable_measurement(
                "silkOutlineHeight",
                "number",
                "mm",
                "missing_geometry",
                "silk_outline",
                Vec::new(),
            ));
        }
    }
    let body_bbox = analysis
        .assembly_bbox
        .as_ref()
        .or(analysis.place_bound_bbox.as_ref());
    match (&analysis.outline_bbox, body_bbox) {
        (Some(outline), Some(body)) => {
            let offset = (outline.min_x_mm - body.min_x_mm)
                .abs()
                .max((outline.max_x_mm - body.max_x_mm).abs())
                .max((outline.min_y_mm - body.min_y_mm).abs())
                .max((outline.max_y_mm - body.max_y_mm).abs());
            values.push(build_numeric_measurement(
                "silkOutlineBodyOffset",
                vec![Sample {
                    value: offset,
                    label: "silk_outline".to_string(),
                }],
                None,
                false,
                "",
                "",
                Vec::new(),
            ));
        }
        (None, _) => values.push(unavailable_measurement(
            "silkOutlineBodyOffset",
            "number",
            "mm",
            "missing_geometry",
            "silk_outline",
            Vec::new(),
        )),
        (_, None) => values.push(unavailable_measurement(
            "silkOutlineBodyOffset",
            "number",
            "mm",
            "missing_geometry",
            "body",
            Vec::new(),
        )),
    }
    if analysis.outline_indices.is_empty() {
        values.push(unavailable_measurement(
            "silkOutlinePadClearance",
            "number",
            "mm",
            "missing_geometry",
            "silk_outline",
            Vec::new(),
        ));
    } else {
        match geometry_clearance_to_pads(group, &analysis.outline_indices) {
            Ok((distance, label, uncertain, notes)) => values.push(build_numeric_measurement(
                "silkOutlinePadClearance",
                vec![Sample {
                    value: distance,
                    label,
                }],
                None,
                uncertain,
                if uncertain { "measurement_uncertain" } else { "" },
                if uncertain { "arc_or_truncated" } else { "" },
                notes,
            )),
            Err((code, detail)) => values.push(unavailable_measurement(
                "silkOutlinePadClearance",
                "number",
                "mm",
                &code,
                &detail,
                Vec::new(),
            )),
        }
    }

    let marker = analysis
        .marker_index
        .and_then(|index| group.package_geometry.get(index));
    if analysis.marker_ambiguous {
        let detail: Vec<String> = analysis
            .marker_candidates
            .iter()
            .filter_map(|index| group.package_geometry.get(*index))
            .map(|object| object.id.clone())
            .collect();
        values.push(build_boolean_measurement(
            "pin1MarkerPresent",
            false,
            true,
            true,
            "ambiguous_silkscreen_marker",
            &detail.join(", "),
        ));
        values.push(build_enum_text_measurement(
            "pin1MarkerType",
            String::new(),
            false,
            true,
            "ambiguous_silkscreen_marker",
            &detail.join(", "),
        ));
        for key in ["pin1MarkerLineWidth", "pin1MarkerSize", "pin1MarkerPadClearance"] {
            values.push(unavailable_measurement(
                key,
                "number",
                "mm",
                "ambiguous_silkscreen_marker",
                &detail.join(", "),
                Vec::new(),
            ));
        }
    } else if let Some(marker) = marker {
        values.push(build_boolean_measurement(
            "pin1MarkerPresent",
            true,
            true,
            false,
            "",
            "",
        ));
        let marker_type = if marker.is_circle { "circle" } else { "marker" };
        values.push(build_enum_text_measurement(
            "pin1MarkerType",
            marker_type.to_string(),
            true,
            false,
            "",
            "",
        ));
        let mut marker_widths: Vec<Sample> = Vec::new();
        for (segment_index, segment) in marker.segments.iter().enumerate() {
            if segment.width_mm > 0.0001 {
                marker_widths.push(Sample {
                    value: segment.width_mm,
                    label: format!("{}#{}", marker.id, segment_index + 1),
                });
            }
        }
        if marker_widths.is_empty() {
            values.push(unavailable_measurement(
                "pin1MarkerLineWidth",
                "number",
                "mm",
                "no_line_width",
                "",
                Vec::new(),
            ));
        } else {
            values.push(build_numeric_measurement(
                "pin1MarkerLineWidth",
                marker_widths,
                None,
                marker.truncated,
                if marker.truncated {
                    "measurement_uncertain"
                } else {
                    ""
                },
                "geometry_truncated",
                Vec::new(),
            ));
        }
        let size = if marker.is_circle {
            marker.bbox.max_dim()
        } else {
            marker.bbox.max_dim()
        };
        values.push(build_numeric_measurement(
            "pin1MarkerSize",
            vec![Sample {
                value: size,
                label: "pin1_marker".to_string(),
            }],
            None,
            marker.truncated,
            if marker.truncated {
                "measurement_uncertain"
            } else {
                ""
            },
            "geometry_truncated",
            Vec::new(),
        ));
        match geometry_clearance_to_pads(group, &[analysis.marker_index.unwrap()]) {
            Ok((distance, label, uncertain, notes)) => values.push(build_numeric_measurement(
                "pin1MarkerPadClearance",
                vec![Sample {
                    value: distance,
                    label,
                }],
                None,
                uncertain,
                if uncertain { "measurement_uncertain" } else { "" },
                if uncertain { "arc_or_truncated" } else { "" },
                notes,
            )),
            Err((code, detail)) => values.push(unavailable_measurement(
                "pin1MarkerPadClearance",
                "number",
                "mm",
                &code,
                &detail,
                Vec::new(),
            )),
        }
    } else {
        let uncertain = matches!(
            analysis.marker_missing_reason.as_str(),
            "pin1_unavailable" | "selector_unmatched"
        );
        values.push(build_boolean_measurement(
            "pin1MarkerPresent",
            false,
            true,
            uncertain,
            &analysis.marker_missing_reason,
            "",
        ));
        let code = if analysis.marker_missing_reason.is_empty() {
            "no_pin1_marker"
        } else {
            analysis.marker_missing_reason.as_str()
        };
        values.push(unavailable_measurement(
            "pin1MarkerType",
            "enum",
            "",
            code,
            "",
            Vec::new(),
        ));
        for key in ["pin1MarkerLineWidth", "pin1MarkerSize", "pin1MarkerPadClearance"] {
            values.push(unavailable_measurement(
                key,
                "number",
                "mm",
                if analysis.marker_missing_reason.is_empty() {
                    "no_pin1_marker"
                } else {
                    &analysis.marker_missing_reason
                },
                "",
                Vec::new(),
            ));
        }
    }
    values
}

fn refdes_text_family(layer: &str) -> Option<&'static str> {
    let upper = trim_upper(layer);
    if !upper.starts_with("REF DES/") {
        return None;
    }
    if upper.contains("SILKSCREEN") {
        Some("silkscreen")
    } else if upper.contains("ASSEMBLY") {
        Some("assembly")
    } else {
        None
    }
}

fn expected_refdes_layer(instance: &FcInstance, family: &str) -> String {
    let side = if instance.mirrored { "BOTTOM" } else { "TOP" };
    let prefix = if family == "assembly" {
        "ASSEMBLY"
    } else {
        "SILKSCREEN"
    };
    format!("REF DES/{prefix}_{side}")
}

fn text_layer_matches_side(text: &FcTextObject, instance: &FcInstance) -> bool {
    let expected_side = if instance.mirrored { "BOTTOM" } else { "TOP" };
    layer_side_from_name(&text.layer, expected_side) == expected_side
}

fn refdes_text_label(instance: &FcInstance, text: &FcTextObject) -> String {
    let layer = text.layer.trim();
    let short = layer.strip_prefix("REF DES/").unwrap_or(layer);
    format!("{}@{}", instance.refdes.trim(), short)
}

fn refdes_text_entries(group: &FcFootprintGroup) -> Vec<(&FcInstance, &FcTextObject)> {
    let mut entries: Vec<(&FcInstance, &FcTextObject)> = Vec::new();
    for instance in &group.instances {
        for text in &instance.texts {
            if refdes_text_family(&text.layer).is_some() {
                entries.push((instance, text));
            }
        }
    }
    entries
}

fn refdes_text_numeric_samples(
    group: &FcFootprintGroup,
    key: &str,
) -> (Vec<Sample>, usize, bool) {
    let entries = refdes_text_entries(group);
    if entries.is_empty() {
        return (Vec::new(), 0, true);
    }
    let mut samples: Vec<Sample> = Vec::new();
    let mut invalid = 0usize;
    for (instance, text) in entries {
        let value = match key {
            "refdesTextHeight" => {
                if text.metrics_valid && text.height_mm > 0.0 {
                    Some(text.height_mm)
                } else {
                    None
                }
            }
            "refdesTextLineWidth" => {
                if text.metrics_valid && text.line_width_mm > 0.0 {
                    Some(text.line_width_mm)
                } else {
                    None
                }
            }
            _ => None,
        };
        match value {
            Some(value) if value.is_finite() && value > 0.0 => {
                samples.push(Sample {
                    value,
                    label: refdes_text_label(instance, text),
                });
            }
            _ => invalid += 1,
        }
    }
    (samples, invalid, false)
}

fn refdes_pad_clearance_samples(group: &FcFootprintGroup) -> (Vec<Sample>, usize, usize, bool) {
    let entries = refdes_text_entries(group);
    if entries.is_empty() {
        return (Vec::new(), 0, 0, true);
    }
    let pads = pad_polygons(group);
    if pads.is_empty() {
        return (Vec::new(), 0, 0, false);
    }
    let mut samples: Vec<Sample> = Vec::new();
    let mut invalid = 0usize;
    for (instance, text) in entries {
        let Some(bbox) = text.bbox.as_ref() else {
            invalid += 1;
            continue;
        };
        let text_poly = bbox_polygon(bbox);
        let mut best: Option<(f64, String)> = None;
        for (pad_label, pad_poly) in &pads {
            let distance = polygon_distance(&text_poly, pad_poly);
            if best.as_ref().map(|(value, _)| distance < *value).unwrap_or(true) {
                best = Some((distance, pad_label.clone()));
            }
        }
        if let Some((distance, nearest)) = best {
            samples.push(Sample {
                value: distance,
                label: format!("{} nearest {}", refdes_text_label(instance, text), nearest),
            });
        } else {
            invalid += 1;
        }
    }
    (samples, invalid, pads.len(), false)
}

fn measure_refdes_numeric(group: &FcFootprintGroup, key: &str) -> FcMeasureValue {
    if key == "refdesPadClearance" {
        let (samples, invalid, pad_count, no_texts) = refdes_pad_clearance_samples(group);
        if no_texts {
            return unavailable_measurement(
                key,
                "number",
                "mm",
                "no_refdes_text",
                "",
                Vec::new(),
            );
        }
        if pad_count == 0 {
            return unavailable_measurement(
                key,
                "number",
                "mm",
                "no_valid_pads",
                "",
                Vec::new(),
            );
        }
        if samples.is_empty() {
            return unavailable_measurement(
                key,
                "number",
                "mm",
                "refdes_bbox_unavailable",
                "",
                Vec::new(),
            );
        }
        let uncertain = invalid > 0;
        let invalid_text = invalid.to_string();
        return build_numeric_measurement(
            key,
            samples,
            None,
            uncertain,
            if uncertain { "measurement_uncertain" } else { "" },
            if uncertain { invalid_text.as_str() } else { "" },
            Vec::new(),
        );
    }
    let (samples, invalid, no_texts) = refdes_text_numeric_samples(group, key);
    if no_texts {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            "no_refdes_text",
            "",
            Vec::new(),
        );
    }
    if samples.is_empty() {
        return unavailable_measurement(
            key,
            "number",
            "mm",
            "refdes_metrics_unavailable",
            "",
            Vec::new(),
        );
    }
    let uncertain = invalid > 0;
    let invalid_text = invalid.to_string();
    build_numeric_measurement(
        key,
        samples,
        None,
        uncertain,
        if uncertain { "measurement_uncertain" } else { "" },
        if uncertain { invalid_text.as_str() } else { "" },
        Vec::new(),
    )
}

fn measure_refdes_presence(group: &FcFootprintGroup, family: &str) -> FcMeasureValue {
    let key = if family == "assembly" {
        "refdesAssemblyPresent"
    } else {
        "refdesSilkPresent"
    };
    if group.instances.is_empty() {
        return build_boolean_measurement(key, false, false, false, "no_instances", "");
    }
    let mut all_present = true;
    for instance in &group.instances {
        let expected_layer = expected_refdes_layer(instance, family);
        let present = instance.texts.iter().any(|text| {
            refdes_text_family(&text.layer) == Some(family)
                && text.layer.eq_ignore_ascii_case(&expected_layer)
        });
        if !present {
            all_present = false;
        }
    }
    build_boolean_measurement(key, all_present, true, false, "", "")
}

fn measure_refdes_matches(group: &FcFootprintGroup) -> FcMeasureValue {
    let entries = refdes_text_entries(group);
    if group.instances.is_empty() {
        return build_boolean_measurement(
            "refdesTextMatchesRefdes",
            false,
            false,
            false,
            "no_instances",
            "",
        );
    }
    if entries.is_empty() {
        return build_boolean_measurement(
            "refdesTextMatchesRefdes",
            false,
            true,
            false,
            "missing_refdes",
            "",
        );
    }
    let mut all_ok = true;
    for instance in &group.instances {
        let has_any = entries
            .iter()
            .any(|(candidate, _)| std::ptr::eq(*candidate, instance));
        if !has_any {
            all_ok = false;
        }
    }
    for (instance, text) in &entries {
        if !text_layer_matches_side(text, instance)
            || text.text.trim() != instance.refdes.trim()
        {
            all_ok = false;
        }
    }
    build_boolean_measurement(
        "refdesTextMatchesRefdes",
        all_ok,
        true,
        false,
        if all_ok { "" } else { "refdes_text_mismatch" },
        "",
    )
}

fn measure_refdes_rotation(group: &FcFootprintGroup) -> FcMeasureValue {
    let entries = refdes_text_entries(group);
    if entries.is_empty() {
        return unavailable_measurement(
            "refdesRotation",
            "enum",
            "",
            "no_refdes_text",
            "",
            Vec::new(),
        );
    }
    let mut tokens: Vec<String> = Vec::new();
    for (_, text) in entries {
        let token = format_angle_token(normalize_angle(text.rotation_deg));
        if !tokens.iter().any(|existing| existing == &token) {
            tokens.push(token);
        }
    }
    tokens.sort_by(|a, b| {
        let na = a.parse::<f64>().unwrap_or(0.0);
        let nb = b.parse::<f64>().unwrap_or(0.0);
        na.total_cmp(&nb)
    });
    build_enum_text_measurement("refdesRotation", tokens.join(","), true, false, "", "")
}

fn refdes_placement_state(group: &FcFootprintGroup, analysis: &GeometryAnalysis) -> Result<bool, (String, String)> {
    let entries = refdes_text_entries(group);
    if entries.is_empty() {
        return Err(("missing_refdes".to_string(), String::new()));
    }
    let Some(place_bbox) = analysis.place_bound_bbox.as_ref() else {
        return Err(("missing_geometry".to_string(), "place_bound".to_string()));
    };
    let mut all_inside = true;
    for (_, text) in entries {
        let Some(bbox) = text.bbox.as_ref() else {
            return Err(("refdes_bbox_unavailable".to_string(), String::new()));
        };
        if !place_bbox.contains_bbox(bbox, 0.01) {
            all_inside = false;
        }
    }
    Ok(all_inside)
}

fn measure_refdes_inside(group: &FcFootprintGroup, analysis: &GeometryAnalysis) -> FcMeasureValue {
    match refdes_placement_state(group, analysis) {
        Ok(inside) => build_boolean_measurement(
            "refdesInsidePlaceBound",
            inside,
            true,
            false,
            if inside { "" } else { "refdes_outside_place_bound" },
            "",
        ),
        Err((code, detail)) => build_boolean_measurement(
            "refdesInsidePlaceBound",
            false,
            true,
            code == "refdes_bbox_unavailable",
            &code,
            &detail,
        ),
    }
}

fn measure_refdes_placement(group: &FcFootprintGroup, analysis: &GeometryAnalysis) -> FcMeasureValue {
    match refdes_placement_state(group, analysis) {
        Ok(inside) => build_enum_text_measurement(
            "refdesPlacement",
            if inside { "inside" } else { "outside" }.to_string(),
            true,
            false,
            "",
            "",
        ),
        Err((code, detail)) => build_enum_text_measurement(
            "refdesPlacement",
            String::new(),
            false,
            code == "refdes_bbox_unavailable",
            &code,
            &detail,
        ),
    }
}

fn measure_refdes_values(group: &FcFootprintGroup) -> Vec<FcMeasureValue> {
    let analysis = analyze_geometry(group);
    vec![
        measure_refdes_presence(group, "silkscreen"),
        measure_refdes_presence(group, "assembly"),
        measure_refdes_matches(group),
        measure_refdes_numeric(group, "refdesTextHeight"),
        measure_refdes_numeric(group, "refdesTextLineWidth"),
        measure_refdes_rotation(group),
        measure_refdes_placement(group, &analysis),
        measure_refdes_inside(group, &analysis),
        measure_refdes_numeric(group, "refdesPadClearance"),
    ]
}

fn recompute_group_measurements(group: &mut FcFootprintGroup) {
    recompute_group_measurements_with_selector(group, "");
}

fn recompute_group_measurements_with_selector(
    group: &mut FcFootprintGroup,
    marker_selector: &str,
) {
    let mut values = measure_all_pins(&group.pins);
    values.extend(measure_pin_role_and_slot_values(&group.pins));
    values.extend(measure_geometry_values_with_selector(group, marker_selector));
    values.extend(measure_refdes_values(group));
    group.measurements = values;
}

fn measure_all_pins(pins: &[FcPin]) -> Vec<FcMeasureValue> {
    let electrical: Vec<&FcPin> = pins.iter().filter(|pin| is_electrical_pin(pin)).collect();
    let peripheral: Vec<&FcPin> = pins
        .iter()
        .filter(|pin| pin.pad_class == FC_PAD_CLASS_PERIPHERAL)
        .collect();
    let exposed: Vec<&FcPin> = pins
        .iter()
        .filter(|pin| pin.pad_class == FC_PAD_CLASS_EXPOSED)
        .collect();
    let (duplicates, unnamed_count) = analyze_pin_number_issues(&electrical);
    let mount_type = classify_mount_type(pins);
    let symbol_type = classify_symbol_type(pins);
    let peripheral_empty = if electrical.is_empty() {
        ("no_electrical_pins", "")
    } else {
        ("no_peripheral_pads", "")
    };
    let exposed_empty = ("no_exposed_pads", "");
    vec![
        measure_pin_count(&electrical, &duplicates, unnamed_count),
        measure_mount_type(&mount_type, !pins.is_empty(), &symbol_type),
        measure_pad_dimension(
            &peripheral,
            "padWidth",
            true,
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_pad_dimension(
            &peripheral,
            "padHeight",
            false,
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_pad_dimension(
            &exposed,
            "exposedPadWidth",
            true,
            exposed_empty.0,
            exposed_empty.1,
        ),
        measure_pad_dimension(
            &exposed,
            "exposedPadHeight",
            false,
            exposed_empty.0,
            exposed_empty.1,
        ),
        measure_pitch(
            &peripheral,
            "pitch",
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_row_col_span(
            &peripheral,
            "rowSpan",
            true,
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_row_col_span(
            &peripheral,
            "colSpan",
            false,
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_overall_span(
            &peripheral,
            "overallSpanX",
            true,
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_overall_span(
            &peripheral,
            "overallSpanY",
            false,
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_pad_shape(
            &peripheral,
            "padShape",
            peripheral_empty.0,
            peripheral_empty.1,
        ),
        measure_pad_shape(
            &exposed,
            "exposedPadShape",
            exposed_empty.0,
            exposed_empty.1,
        ),
        measure_hole_diameter(&electrical),
    ]
}

fn apply_template_role_overrides(
    group: &FcFootprintGroup,
    overrides: &FcPinRoleOverrides,
) -> FcFootprintGroup {
    let mut effective = group.clone();
    if overrides.exposed_pin_numbers.is_empty()
        && overrides.mechanical_pin_numbers.is_empty()
        && overrides.locating_hole_pin_numbers.is_empty()
    {
        return effective;
    }
    apply_pin_role_overrides(&mut effective.pins, overrides);
    let electrical_count = effective.pins.iter().filter(|pin| is_electrical_pin(pin)).count();
    effective.pin_count = electrical_count;
    effective.mechanical_pin_count = effective
        .pins
        .iter()
        .filter(|pin| pin.pad_class == FC_PAD_CLASS_MECHANICAL)
        .count();
    effective.locating_hole_count = effective
        .pins
        .iter()
        .filter(|pin| pin.pad_class == FC_PAD_CLASS_LOCATING_HOLE)
        .count();
    effective.mount_type = classify_mount_type(&effective.pins);
    effective.symbol_type = classify_symbol_type(&effective.pins);
    recompute_group_measurements(&mut effective);
    effective
}

fn build_group_from_skill(group: &SkillGroup) -> FcFootprintGroup {
    let footprint_name = {
        let trimmed = group.footprint_name.trim();
        if trimmed.is_empty() {
            "UNNAMED".to_string()
        } else {
            trimmed.to_string()
        }
    };
    let mut instances = group.instances.clone();
    for instance in &mut instances {
        normalize_instance_texts(instance);
    }
    let mut refdes: Vec<String> = Vec::new();
    let mut layer_counts = FcLayerCounts::default();
    for instance in &instances {
        let name = instance.refdes.trim();
        if !name.is_empty() && !refdes.iter().any(|item| item == name) {
            refdes.push(name.to_string());
        }
        if instance.mirrored {
            layer_counts.bottom += 1;
        } else {
            layer_counts.top += 1;
        }
    }
    let mut layers = Vec::new();
    if layer_counts.top > 0 {
        layers.push("TOP".to_string());
    }
    if layer_counts.bottom > 0 {
        layers.push("BOTTOM".to_string());
    }
    let representative = instances
        .iter()
        .find(|instance| {
            instance.mirrored == group.representative_mirrored
                && (instance.rotation_deg - group.representative_rotation_deg).abs() < 0.01
                && (instance.x_mm - group.representative_x_mm).abs() < 0.01
                && (instance.y_mm - group.representative_y_mm).abs() < 0.01
        })
        .cloned()
        .unwrap_or_else(|| FcInstance {
            refdes: instances
                .first()
                .map(|instance| instance.refdes.clone())
                .unwrap_or_default(),
            layer: if group.representative_mirrored {
                "BOTTOM".to_string()
            } else {
                "TOP".to_string()
            },
            x_mm: group.representative_x_mm,
            y_mm: group.representative_y_mm,
            rotation_deg: group.representative_rotation_deg,
            mirrored: group.representative_mirrored,
            texts: Vec::new(),
        });

    let mut pins: Vec<FcPin> = group
        .pins
        .iter()
        .map(|pin| {
            let dx = pin.x_mm - group.representative_x_mm;
            let dy = pin.y_mm - group.representative_y_mm;
            let (local_x, local_y) =
                normalize_local_offset(dx, dy, group.representative_rotation_deg);
            let local_rotation = normalize_angle(pin.rotation_deg - group.representative_rotation_deg);
            let pad_shape = classify_pad_shape_from_raw(&pin.pad_figure, pin.pad_valid);
            FcPin {
                number: pin.number.trim().to_string(),
                padstack: pin.padstack.trim().to_string(),
                x_mm: pin.x_mm,
                y_mm: pin.y_mm,
                local_x_mm: local_x,
                local_y_mm: local_y,
                rotation_deg: pin.rotation_deg,
                local_rotation_deg: local_rotation,
                is_through: pin.is_through,
                is_mechanical: pin.is_mechanical,
                pad_class: String::new(),
                pad_width_mm: pin.pad_width_mm,
                pad_height_mm: pin.pad_height_mm,
                pad_figure: trim_upper(&pin.pad_figure),
                pad_shape,
                pad_valid: pin.pad_valid,
                hole_type: trim_upper(&pin.hole_type),
                drill_diameter_mm: pin.drill_diameter_mm,
                drill_width_mm: pin.drill_width_mm,
                drill_height_mm: pin.drill_height_mm,
                plating: trim_upper(&pin.plating),
                padstack_usage: trim_upper(&pin.padstack_usage),
            }
        })
        .collect();
    classify_pad_roles(&mut pins);

    let fallback_side = if group.representative_mirrored {
        "BOTTOM"
    } else {
        "TOP"
    };
    let package_geometry: Vec<FcGeometryObject> = group
        .package_geometry
        .iter()
        .enumerate()
        .filter_map(|(index, object)| {
            normalize_geometry_object(
                object,
                group.representative_x_mm,
                group.representative_y_mm,
                group.representative_rotation_deg,
                group.representative_mirrored,
                fallback_side,
                index,
            )
        })
        .collect();
    let mut model3d = group.model3d.clone();
    if !model3d.available && model3d.reason_code.trim().is_empty() {
        model3d.reason_code = "model3d_unavailable".to_string();
    }

    let electrical: Vec<&FcPin> = pins.iter().filter(|pin| is_electrical_pin(pin)).collect();
    let mount_type = classify_mount_type(&pins);
    let symbol_type = classify_symbol_type(&pins);
    let (duplicates, unnamed_count) = analyze_pin_number_issues(&electrical);

    let mut diagnostics: Vec<FcIssue> = Vec::new();
    if !duplicates.is_empty() {
        diagnostics.push(FcIssue {
            code: "duplicate_pin_numbers".to_string(),
            detail: duplicates.join(", "),
        });
    }
    if unnamed_count > 0 {
        diagnostics.push(FcIssue {
            code: "unnamed_pin_numbers".to_string(),
            detail: unnamed_count.to_string(),
        });
    }
    let invalid_pad_count = electrical.iter().filter(|pin| !pin.pad_valid).count();
    if invalid_pad_count > 0 {
        diagnostics.push(FcIssue {
            code: "partial_invalid_pads".to_string(),
            detail: invalid_pad_count.to_string(),
        });
    }

    let mechanical_pin_count = pins
        .iter()
        .filter(|pin| pin.pad_class == FC_PAD_CLASS_MECHANICAL)
        .count();
    let locating_hole_count = pins
        .iter()
        .filter(|pin| pin.pad_class == FC_PAD_CLASS_LOCATING_HOLE)
        .count();
    let mut fc_group = FcFootprintGroup {
        footprint_name,
        symbol_name: group.symbol_name.trim().to_string(),
        library_path: String::new(),
        source_hint: String::new(),
        refdes,
        instance_count: instances.len(),
        layer_counts,
        layers,
        pin_count: electrical.len(),
        total_pin_count: pins.len(),
        mechanical_pin_count,
        locating_hole_count,
        mount_type,
        symbol_type,
        representative,
        instances,
        pins,
        package_geometry,
        model3d,
        measurements: Vec::new(),
        diagnostics,
    };
    recompute_group_measurements(&mut fc_group);
    fc_group
}

fn build_snapshot_from_skill(
    skill: SkillBoardSnapshot,
    snapshot_id: String,
    captured_at: u64,
    app_version: String,
) -> CommandResult<FcBoardSnapshot> {
    if !skill.ok {
        let message = if skill.error.trim().is_empty() {
            "Allegro could not read the current board.".to_string()
        } else {
            skill.error.trim().to_string()
        };
        return Err(fc_error("FC_BOARD_READ_FAILED", message.clone(), message));
    }
    let groups: Vec<FcFootprintGroup> = skill
        .groups
        .iter()
        .map(build_group_from_skill)
        .collect();
    let component_count = if skill.component_count > 0 {
        skill.component_count
    } else {
        groups.iter().map(|group| group.instance_count).sum()
    };
    Ok(FcBoardSnapshot {
        schema_version: FC_TEMPLATE_SCHEMA_VERSION,
        snapshot_id,
        captured_at,
        app_version,
        design_name: skill.design_name.trim().to_string(),
        design_path: skill.design_path.trim().to_string(),
        units: skill.units.trim().to_string(),
        accuracy: skill.accuracy,
        read_only: skill.read_only,
        design_modified: skill.design_modified,
        allegro_version: skill.allegro_version.trim().to_string(),
        component_count,
        unique_group_count: groups.len(),
        warnings: skill.warnings,
        groups,
    })
}

// -- Evaluation and comparison ----------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcManualDistance {
    pub id: String,
    pub label: String,
    pub measured: Option<f64>,
    pub expected: Option<f64>,
    pub unit: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcOverlayReview {
    pub status: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcOverrideInput {
    pub status: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcOverrideApplied {
    pub status: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcEvaluateInput {
    pub snapshot_id: String,
    pub bindings: HashMap<String, String>,
    pub manual_values: HashMap<String, HashMap<String, f64>>,
    pub manual_distances: HashMap<String, Vec<FcManualDistance>>,
    pub overlay_reviews: HashMap<String, FcOverlayReview>,
    pub overrides: HashMap<String, HashMap<String, FcOverrideInput>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcInstanceResult {
    pub label: String,
    pub layer: String,
    pub expected_text: String,
    pub measured_text: String,
    pub expected_x: Option<f64>,
    pub expected_y: Option<f64>,
    pub measured_x: Option<f64>,
    pub measured_y: Option<f64>,
    pub local_x: Option<f64>,
    pub local_y: Option<f64>,
    pub delta: Option<f64>,
    pub over_limit: Option<f64>,
    pub status: String,
    pub reason_code: String,
    pub reason_detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcWarning {
    pub code: String,
    pub category: String,
    pub pins: Vec<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcSourceSummary {
    pub source: String,
    pub total: usize,
    pub pass: usize,
    pub fail: usize,
    pub review: usize,
    pub unable: usize,
    pub not_checked: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcComparison {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub source: String,
    pub standard_source: String,
    pub category: String,
    pub unit: String,
    pub datum: String,
    pub expected: Option<f64>,
    pub tolerance: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub expected_text: String,
    pub expected_display: String,
    pub measured_min: Option<f64>,
    pub measured_max: Option<f64>,
    pub measured_median: Option<f64>,
    pub measured_dominant: Option<f64>,
    pub measured_text: String,
    pub measured_display: String,
    pub delta: Option<f64>,
    pub over_limit: Option<f64>,
    pub status: String,
    pub auto_status: String,
    pub reason_code: String,
    pub reason_detail: String,
    pub worst_label: String,
    pub overridden: Option<FcOverrideApplied>,
    pub instance_results: Vec<FcInstanceResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcGroupResult {
    pub footprint_name: String,
    pub symbol_name: String,
    pub bound: bool,
    pub spec_id: String,
    pub spec_name: String,
    pub spec_updated_at: u64,
    pub spec_unit: String,
    pub standard_refs: FcStandardRefs,
    pub refdes: Vec<String>,
    pub instance_count: usize,
    pub layer_counts: FcLayerCounts,
    pub layers: Vec<String>,
    pub mount_type: String,
    pub measured_pin_count: usize,
    pub locating_hole_count: usize,
    pub symbol_type: String,
    pub status: String,
    pub auto_status: String,
    pub comparisons: Vec<FcComparison>,
    pub warnings: Vec<FcWarning>,
    pub measurements: Vec<FcMeasureValue>,
    pub pads: Vec<FcPin>,
    pub diagnostics: Vec<FcIssue>,
    pub overlay_review: Option<FcOverlayReview>,
    pub manual_distances: Vec<FcManualDistance>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcStatusCounts {
    pub pass: usize,
    pub fail: usize,
    pub review: usize,
    pub unable: usize,
    pub not_checked: usize,
}

impl FcStatusCounts {
    fn record(&mut self, status: &str) {
        match status {
            "pass" => self.pass += 1,
            "fail" => self.fail += 1,
            "review" => self.review += 1,
            "unable" => self.unable += 1,
            _ => self.not_checked += 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcEvaluationReport {
    pub schema_version: u32,
    pub evaluated_at: u64,
    pub snapshot_id: String,
    pub captured_at: u64,
    pub app_version: String,
    pub design_name: String,
    pub design_path: String,
    pub units: String,
    pub accuracy: i32,
    pub read_only: bool,
    pub design_modified: bool,
    pub allegro_version: String,
    pub component_count: usize,
    pub unique_group_count: usize,
    pub bound_group_count: usize,
    pub unbound_group_count: usize,
    pub status_counts: FcStatusCounts,
    pub source_summaries: Vec<FcSourceSummary>,
    pub groups: Vec<FcGroupResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FcReportExportResult {
    pub output_path: String,
    pub bytes_written: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FcReportExportDoc {
    pub format: String,
    pub version: u32,
    pub exported_at: u64,
    pub report: FcEvaluationReport,
}

impl Default for FcReportExportDoc {
    fn default() -> Self {
        Self {
            format: FC_REPORT_FORMAT.to_string(),
            version: FC_REPORT_VERSION,
            exported_at: 0,
            report: FcEvaluationReport::default(),
        }
    }
}

#[derive(Debug, Clone)]
struct NumericMeasured {
    min: f64,
    max: f64,
    median: f64,
    dominant: Option<f64>,
    min_label: String,
    max_label: String,
    uncertain: bool,
    uncertain_reason_code: String,
    uncertain_reason_detail: String,
}

const FC_OVERRIDE_STATUSES: &[&str] = &["pass", "fail", "review", "unable"];

fn status_rank(status: &str) -> u8 {
    match status {
        "fail" => 4,
        "review" => 3,
        "unable" => 2,
        "not_checked" => 1,
        "pass" => 0,
        _ => 1,
    }
}

fn aggregate_status(statuses: impl IntoIterator<Item = String>) -> String {
    let mut best = "pass";
    let mut any = false;
    for status in statuses {
        any = true;
        if status_rank(&status) > status_rank(best) {
            best = match status.as_str() {
                "fail" => "fail",
                "review" => "review",
                "unable" => "unable",
                "not_checked" => "not_checked",
                "pass" => "pass",
                _ => "not_checked",
            };
        }
    }
    if any {
        best.to_string()
    } else {
        "not_checked".to_string()
    }
}

fn unit_precision(unit: &str) -> f64 {
    let lower = trim_lower(unit);
    if lower.is_empty() {
        1.0
    } else if lower == "mil" {
        0.1
    } else {
        0.01
    }
}

fn precision_decimals(precision: f64) -> usize {
    if precision >= 0.5 {
        0
    } else if (precision - 0.1).abs() < 1e-9 {
        1
    } else {
        2
    }
}

fn conversion_factor_to_unit(unit: &str) -> f64 {
    if trim_lower(unit) == "mil" {
        MIL_PER_MM
    } else {
        1.0
    }
}

fn round_scaled(value: f64, precision: f64) -> i64 {
    (value / precision).round() as i64
}

fn round_to_precision(value: f64, precision: f64) -> f64 {
    let rounded = (value / precision).round() * precision;
    let cleaned = (rounded * 1_000_000.0).round() / 1_000_000.0;
    if cleaned.abs() < precision * 1.0e-6 {
        0.0
    } else {
        cleaned
    }
}

fn scaled_display(scaled: i64, precision: f64) -> f64 {
    round_to_precision(scaled as f64 * precision, precision)
}

fn format_precision(value: f64, precision: f64) -> String {
    format!("{:.*}", precision_decimals(precision), value)
}

fn format_expected_display(
    expected: Option<f64>,
    tolerance: Option<f64>,
    min_expected: Option<f64>,
    max_expected: Option<f64>,
    unit: &str,
    precision: f64,
) -> String {
    let suffix = if unit.trim().is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    if let (Some(min_value), Some(max_value)) = (min_expected, max_expected) {
        return format!(
            "{} ~ {}{}",
            format_precision(min_value, precision),
            format_precision(max_value, precision),
            suffix
        );
    }
    if let Some(nominal) = expected {
        let tolerance_value = tolerance.unwrap_or(0.0);
        return format!(
            "{} ± {}{}",
            format_precision(nominal, precision),
            format_precision(tolerance_value, precision),
            suffix
        );
    }
    String::new()
}

fn format_measured_display(min_display: f64, max_display: f64, unit: &str, precision: f64) -> String {
    let suffix = if unit.trim().is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    if (min_display - max_display).abs() < precision * 0.25 {
        format!("{}{}", format_precision(min_display, precision), suffix)
    } else {
        format!(
            "{} ~ {}{}",
            format_precision(min_display, precision),
            format_precision(max_display, precision),
            suffix
        )
    }
}

fn build_numeric_comparison(
    key: &str,
    label: &str,
    source: &str,
    unit: &str,
    expected: Option<f64>,
    tolerance: Option<f64>,
    min_expected: Option<f64>,
    max_expected: Option<f64>,
    measured: Result<NumericMeasured, (String, String)>,
) -> FcComparison {
    let precision = unit_precision(unit);
    let range_configured = min_expected.is_some() && max_expected.is_some();
    let nominal_configured = expected.is_some();
    let configured = range_configured || nominal_configured;
    let mut comparison = FcComparison {
        key: key.to_string(),
        label: label.to_string(),
        kind: "number".to_string(),
        source: source.to_string(),
        unit: unit.to_string(),
        expected,
        tolerance,
        min: min_expected,
        max: max_expected,
        expected_display: format_expected_display(
            expected,
            tolerance,
            min_expected,
            max_expected,
            unit,
            precision,
        ),
        ..FcComparison::default()
    };
    match measured {
        Ok(input) => {
            let min_display = round_to_precision(input.min, precision);
            let max_display = round_to_precision(input.max, precision);
            let median_display = round_to_precision(input.median, precision);
            let dominant_display = input
                .dominant
                .map(|value| round_to_precision(value, precision));
            comparison.measured_min = Some(min_display);
            comparison.measured_max = Some(max_display);
            comparison.measured_median = Some(median_display);
            comparison.measured_dominant = dominant_display;
            comparison.measured_display =
                format_measured_display(min_display, max_display, unit, precision);
            if !configured {
                comparison.auto_status = "not_checked".to_string();
                comparison.status = "not_checked".to_string();
                comparison.reason_code = "not_configured".to_string();
                return comparison;
            }
            let (lower, upper, target) = if range_configured {
                let min_value = min_expected.unwrap_or(0.0);
                let max_value = max_expected.unwrap_or(0.0);
                (min_value, max_value, (min_value + max_value) / 2.0)
            } else {
                let nominal = expected.unwrap_or(0.0);
                let tolerance_value = tolerance.unwrap_or(0.0);
                (nominal - tolerance_value, nominal + tolerance_value, nominal)
            };
            let lower_scaled = round_scaled(lower, precision);
            let upper_scaled = round_scaled(upper, precision);
            let target_scaled = round_scaled(target, precision);
            let min_scaled = round_scaled(input.min, precision);
            let max_scaled = round_scaled(input.max, precision);
            let low_excess = (lower_scaled - min_scaled).max(0);
            let high_excess = (max_scaled - upper_scaled).max(0);
            let out_low = min_scaled < lower_scaled;
            let out_high = max_scaled > upper_scaled;
            let low_deviation = min_scaled - target_scaled;
            let high_deviation = max_scaled - target_scaled;
            let choose_high = if out_low || out_high {
                high_excess > low_excess
                    || (high_excess == low_excess
                        && high_deviation.abs() >= low_deviation.abs())
            } else {
                high_deviation.abs() >= low_deviation.abs()
            };
            let (worst_label, deviation_scaled, over_scaled) = if choose_high {
                (
                    input.max_label.clone(),
                    high_deviation,
                    if out_high { high_excess } else { 0 },
                )
            } else {
                (
                    input.min_label.clone(),
                    low_deviation,
                    if out_low { low_excess } else { 0 },
                )
            };
            comparison.worst_label = worst_label;
            comparison.delta = Some(scaled_display(deviation_scaled, precision));
            comparison.over_limit = Some(scaled_display(over_scaled, precision));
            if out_low || out_high {
                comparison.auto_status = "fail".to_string();
                comparison.reason_code = "out_of_tolerance".to_string();
            } else if input.uncertain {
                comparison.auto_status = "review".to_string();
                comparison.reason_code = if input.uncertain_reason_code.is_empty() {
                    "measurement_uncertain".to_string()
                } else {
                    input.uncertain_reason_code.clone()
                };
                comparison.reason_detail = input.uncertain_reason_detail.clone();
            } else if upper_scaled > lower_scaled
                && (min_scaled == lower_scaled || max_scaled == upper_scaled)
            {
                comparison.auto_status = "review".to_string();
                comparison.reason_code = "boundary_value".to_string();
            } else {
                comparison.auto_status = "pass".to_string();
            }
            comparison.status = comparison.auto_status.clone();
            comparison
        }
        Err((code, detail)) => {
            if !configured {
                comparison.auto_status = "not_checked".to_string();
                comparison.status = "not_checked".to_string();
                comparison.reason_code = "not_configured".to_string();
                return comparison;
            }
            comparison.auto_status = "unable".to_string();
            comparison.status = "unable".to_string();
            comparison.reason_code = if code.is_empty() {
                "no_measurement".to_string()
            } else {
                code
            };
            comparison.reason_detail = detail;
            comparison
        }
    }
}

fn build_pin_count_comparison(group: &FcFootprintGroup, expected: u32) -> FcComparison {
    let measured_count = group.pin_count as u32;
    let delta = measured_count as i64 - expected as i64;
    let duplicate_detail = group
        .diagnostics
        .iter()
        .find(|issue| issue.code == "duplicate_pin_numbers")
        .map(|issue| issue.detail.clone());
    let unnamed_detail = group
        .diagnostics
        .iter()
        .find(|issue| issue.code == "unnamed_pin_numbers")
        .map(|issue| issue.detail.clone());
    let (auto_status, reason_code, reason_detail) = if measured_count != expected {
        (
            "fail".to_string(),
            "count_mismatch".to_string(),
            String::new(),
        )
    } else if let Some(detail) = duplicate_detail {
        (
            "review".to_string(),
            "duplicate_pin_numbers".to_string(),
            detail,
        )
    } else if let Some(detail) = unnamed_detail {
        (
            "review".to_string(),
            "unnamed_pin_numbers".to_string(),
            detail,
        )
    } else {
        ("pass".to_string(), String::new(), String::new())
    };
    FcComparison {
        key: "pinCount".to_string(),
        label: "pinCount".to_string(),
        kind: "integer".to_string(),
        source: "auto".to_string(),
        standard_source: String::new(),
        category: String::new(),
        unit: String::new(),
        datum: String::new(),
        expected: Some(expected as f64),
        tolerance: None,
        min: None,
        max: None,
        expected_text: String::new(),
        expected_display: expected.to_string(),
        measured_min: Some(measured_count as f64),
        measured_max: Some(measured_count as f64),
        measured_median: Some(measured_count as f64),
        measured_dominant: None,
        measured_text: String::new(),
        measured_display: measured_count.to_string(),
        delta: Some(delta as f64),
        over_limit: Some(delta.abs() as f64),
        status: auto_status.clone(),
        auto_status,
        reason_code,
        reason_detail,
        worst_label: String::new(),
        overridden: None,
        instance_results: Vec::new(),
    }
}

fn build_mount_type_comparison(group: &FcFootprintGroup, expected_raw: &str) -> FcComparison {
    let expected = trim_upper(expected_raw);
    let measurement = group
        .measurements
        .iter()
        .find(|item| item.key == "mountType");
    let measured_text = measurement
        .map(|item| item.value_text.clone())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| group.mount_type.clone());
    let mut comparison = FcComparison {
        key: "mountType".to_string(),
        label: "mountType".to_string(),
        kind: "enum".to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected.clone(),
        expected_display: expected.clone(),
        measured_text: measured_text.clone(),
        measured_display: measured_text.clone(),
        ..FcComparison::default()
    };
    match measurement {
        Some(item) if !item.available => {
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = if item.reason_code.is_empty() {
                "no_measurement".to_string()
            } else {
                item.reason_code.clone()
            };
            comparison.reason_detail = item.reason_detail.clone();
        }
        Some(item) if item.uncertain => {
            comparison.auto_status = "review".to_string();
            comparison.reason_code = if item.reason_code.is_empty() {
                "measurement_uncertain".to_string()
            } else {
                item.reason_code.clone()
            };
            comparison.reason_detail = item.reason_detail.clone();
        }
        Some(_) if trim_upper(&measured_text) == expected => {
            comparison.auto_status = "pass".to_string();
        }
        Some(_) => {
            comparison.auto_status = "fail".to_string();
            comparison.reason_code = "mount_mismatch".to_string();
        }
        None => {
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = "no_measurement".to_string();
        }
    }
    comparison.status = comparison.auto_status.clone();
    comparison
}

fn normalize_shape_tokens(value: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    for part in value.split(|ch: char| matches!(ch, ',' | ';' | '+' | '/' | ' ' | '\t' | '|')) {
        let token = trim_lower(part);
        if token.is_empty() {
            continue;
        }
        let canonical = match token.as_str() {
            "rect" | "rectangle" => "rectangle",
            "square" => "square",
            "round" | "circle" => "circle",
            "oval" | "oblong" | "oblong_x" | "oblong_y" => "oblong",
            "rounded" | "rounded_rect" | "rounded_rectangle" | "roundrect" => {
                "rounded_rectangle"
            }
            "shape" | "custom" => "custom",
            "unknown" => "unknown",
            _ => token.as_str(),
        };
        if !tokens.iter().any(|item| item == canonical) {
            tokens.push(canonical.to_string());
        }
    }
    tokens.sort();
    tokens
}

fn build_pad_shape_comparison(parameter: &FcParameter, group: &FcFootprintGroup) -> FcComparison {
    let expected_text = parameter.expected_text.trim().to_string();
    let key = parameter.key.trim();
    let measurement = group
        .measurements
        .iter()
        .find(|item| item.key == key);
    let measured_text = measurement
        .map(|item| item.value_text.clone())
        .unwrap_or_default();
    let configured = !expected_text.is_empty();
    let mut comparison = FcComparison {
        key: key.to_string(),
        label: if parameter.label.trim().is_empty() {
            key.to_string()
        } else {
            parameter.label.trim().to_string()
        },
        kind: "enum".to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        measured_text: measured_text.clone(),
        measured_display: measured_text.clone(),
        ..FcComparison::default()
    };
    if !configured {
        comparison.auto_status = "not_checked".to_string();
        comparison.status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    }
    match measurement {
        Some(item) if !item.available => {
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = if item.reason_code.is_empty() {
                "no_measurement".to_string()
            } else {
                item.reason_code.clone()
            };
            comparison.reason_detail = item.reason_detail.clone();
        }
        Some(item) if item.uncertain => {
            comparison.auto_status = "review".to_string();
            comparison.reason_code = if item.reason_code.is_empty() {
                "measurement_uncertain".to_string()
            } else {
                item.reason_code.clone()
            };
            comparison.reason_detail = item.reason_detail.clone();
        }
        Some(_) => {
            let expected_tokens = normalize_shape_tokens(&expected_text);
            let measured_tokens = normalize_shape_tokens(&measured_text);
            if expected_tokens == measured_tokens {
                comparison.auto_status = "pass".to_string();
            } else {
                comparison.auto_status = "fail".to_string();
                comparison.reason_code = "shape_mismatch".to_string();
            }
        }
        None => {
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = "no_measurement".to_string();
        }
    }
    comparison.status = comparison.auto_status.clone();
    comparison
}

fn numeric_measured_from_measurement(
    measurement: Option<&FcMeasureValue>,
    unit: &str,
) -> Result<NumericMeasured, (String, String)> {
    match measurement {
        None => Err(("no_measurement".to_string(), String::new())),
        Some(item) if !item.available => Err((
            if item.reason_code.is_empty() {
                "no_measurement".to_string()
            } else {
                item.reason_code.clone()
            },
            item.reason_detail.clone(),
        )),
        Some(item) => {
            let factor = conversion_factor_to_unit(unit);
            let min = item.min.unwrap_or(0.0) * factor;
            let max = item.max.unwrap_or(0.0) * factor;
            let median = item.median.unwrap_or(0.0) * factor;
            let dominant = item.dominant.map(|value| value * factor);
            Ok(NumericMeasured {
                min,
                max,
                median,
                dominant,
                min_label: item.extreme_min_label.clone(),
                max_label: item.extreme_max_label.clone(),
                uncertain: item.uncertain,
                uncertain_reason_code: item.reason_code.clone(),
                uncertain_reason_detail: item.reason_detail.clone(),
            })
        }
    }
}

fn build_numeric_comparison_from_measurement(
    parameter: &FcParameter,
    measurement: Option<&FcMeasureValue>,
    unit: &str,
) -> FcComparison {
    let label = if parameter.label.trim().is_empty() {
        parameter.key.clone()
    } else {
        parameter.label.trim().to_string()
    };
    let measured = numeric_measured_from_measurement(measurement, unit);
    build_numeric_comparison(
        &parameter.key,
        &label,
        "auto",
        unit,
        parameter.expected,
        parameter.tolerance,
        parameter.min,
        parameter.max,
        measured,
    )
}

fn build_builtin_numeric_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template_unit: &str,
) -> FcComparison {
    let measurement = group
        .measurements
        .iter()
        .find(|item| item.key == parameter.key);
    let unit = if is_count_or_scale_key(&parameter.key) || parameter.key == "model3dRotation" {
        parameter.unit.as_str()
    } else {
        template_unit
    };
    build_numeric_comparison_from_measurement(parameter, measurement, unit)
}

fn build_custom_numeric_comparison(
    parameter: &FcParameter,
    template_unit: &str,
    manual_value: Option<f64>,
) -> FcComparison {
    let label = if parameter.label.trim().is_empty() {
        parameter.key.clone()
    } else {
        parameter.label.trim().to_string()
    };
    let measured: Result<NumericMeasured, (String, String)> = match manual_value {
        Some(value) if value.is_finite() => Ok(NumericMeasured {
            min: value,
            max: value,
            median: value,
            dominant: None,
            min_label: String::new(),
            max_label: String::new(),
            uncertain: false,
            uncertain_reason_code: String::new(),
            uncertain_reason_detail: String::new(),
        }),
        _ => Err(("missing_manual_value".to_string(), String::new())),
    };
    build_numeric_comparison(
        &parameter.key,
        &label,
        "manual",
        template_unit,
        parameter.expected,
        parameter.tolerance,
        parameter.min,
        parameter.max,
        measured,
    )
}

fn comparison_label(parameter: &FcParameter) -> String {
    let label = parameter.label.trim();
    if label.is_empty() {
        parameter.key.clone()
    } else {
        label.to_string()
    }
}

fn bool_text(value: bool) -> String {
    if value { "true" } else { "false" }.to_string()
}

fn numeric_parameter_configured(parameter: &FcParameter) -> bool {
    parameter.expected.is_some() || (parameter.min.is_some() && parameter.max.is_some())
}

fn build_configured_numeric_failure_comparison(
    parameter: &FcParameter,
    unit: &str,
    status: &str,
    code: &str,
    detail: &str,
) -> FcComparison {
    let precision = unit_precision(unit);
    FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: "number".to_string(),
        source: "auto".to_string(),
        unit: unit.to_string(),
        expected: parameter.expected,
        tolerance: parameter.tolerance,
        min: parameter.min,
        max: parameter.max,
        expected_display: format_expected_display(
            parameter.expected,
            parameter.tolerance,
            parameter.min,
            parameter.max,
            unit,
            precision,
        ),
        measured_text: String::new(),
        measured_display: String::new(),
        status: status.to_string(),
        auto_status: status.to_string(),
        reason_code: code.to_string(),
        reason_detail: detail.to_string(),
        ..FcComparison::default()
    }
}

fn build_boolean_measurement_comparison(
    parameter: &FcParameter,
    measurement: Option<&FcMeasureValue>,
) -> FcComparison {
    let expected = parameter.expected_bool;
    let expected_text = expected.map(bool_text).unwrap_or_default();
    let measured_text = measurement
        .map(|item| item.value_text.clone())
        .unwrap_or_default();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_BOOLEAN.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        measured_text: measured_text.clone(),
        measured_display: measured_text.clone(),
        ..FcComparison::default()
    };
    let Some(expected) = expected else {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    };
    let Some(measurement) = measurement else {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = "no_measurement".to_string();
        return comparison;
    };
    if !measurement.available {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = if measurement.reason_code.is_empty() {
            "no_measurement".to_string()
        } else {
            measurement.reason_code.clone()
        };
        comparison.reason_detail = measurement.reason_detail.clone();
        return comparison;
    }
    if measurement.uncertain {
        comparison.status = "review".to_string();
        comparison.auto_status = "review".to_string();
        comparison.reason_code = if measurement.reason_code.is_empty() {
            "measurement_uncertain".to_string()
        } else {
            measurement.reason_code.clone()
        };
        comparison.reason_detail = measurement.reason_detail.clone();
        return comparison;
    }
    let actual = parse_bool_text(&measurement.value_text).unwrap_or(false);
    if actual == expected {
        comparison.status = "pass".to_string();
        comparison.auto_status = "pass".to_string();
        return comparison;
    }
    comparison.status = "fail".to_string();
    comparison.auto_status = "fail".to_string();
    let (code, detail) = match parameter.key.as_str() {
        "refdesSilkPresent" | "refdesAssemblyPresent" => {
            if expected {
                ("missing_refdes", String::new())
            } else {
                ("unexpected_refdes", String::new())
            }
        }
        _ => {
            if expected {
                (
                    "missing_geometry",
                    if measurement.reason_code.is_empty() {
                        parameter.key.clone()
                    } else {
                        measurement.reason_detail.clone()
                    },
                )
            } else {
                ("unexpected_geometry", String::new())
            }
        }
    };
    comparison.reason_code = code.to_string();
    comparison.reason_detail = detail;
    comparison
}

fn build_generic_enum_comparison(
    parameter: &FcParameter,
    measurement: Option<&FcMeasureValue>,
    expected_tokens: &[String],
    measured_tokens: &[String],
    mismatch_code: &str,
) -> FcComparison {
    let expected_text = parameter.expected_text.trim().to_string();
    let measured_text = measurement
        .map(|item| item.value_text.clone())
        .unwrap_or_default();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_ENUM.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: if expected_text.is_empty() {
            expected_tokens.join(",")
        } else {
            expected_text.clone()
        },
        measured_text: measured_text.clone(),
        measured_display: measured_text.clone(),
        ..FcComparison::default()
    };
    if parameter.expected_text.trim().is_empty() {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    }
    match measurement {
        None => {
            comparison.status = "unable".to_string();
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = "no_measurement".to_string();
        }
        Some(item) if !item.available => {
            comparison.status = "unable".to_string();
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = if item.reason_code.is_empty() {
                "no_measurement".to_string()
            } else {
                item.reason_code.clone()
            };
            comparison.reason_detail = item.reason_detail.clone();
        }
        Some(item) if item.uncertain => {
            comparison.status = "review".to_string();
            comparison.auto_status = "review".to_string();
            comparison.reason_code = if item.reason_code.is_empty() {
                "measurement_uncertain".to_string()
            } else {
                item.reason_code.clone()
            };
            comparison.reason_detail = item.reason_detail.clone();
        }
        Some(_) => {
            if expected_tokens == measured_tokens {
                comparison.status = "pass".to_string();
                comparison.auto_status = "pass".to_string();
            } else {
                comparison.status = "fail".to_string();
                comparison.auto_status = "fail".to_string();
                comparison.reason_code = mismatch_code.to_string();
            }
        }
    }
    comparison
}

fn build_mechanical_shape_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
) -> FcComparison {
    let entries = filter_role_entries(
        role_entries(&group.pins, FC_PAD_CLASS_MECHANICAL),
        &parameter.pin_numbers,
    );
    let measurement = measure_mechanical_shape_entries(&entries);
    let expected_tokens = normalize_shape_tokens(&parameter.expected_text);
    let measured_tokens = normalize_shape_tokens(&measurement.value_text);
    build_generic_enum_comparison(
        parameter,
        Some(&measurement),
        &expected_tokens,
        &measured_tokens,
        "shape_mismatch",
    )
}

fn build_role_numeric_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template_unit: &str,
) -> FcComparison {
    let class = if parameter.key.starts_with("locatingHole") {
        FC_PAD_CLASS_LOCATING_HOLE
    } else {
        FC_PAD_CLASS_MECHANICAL
    };
    let entries = filter_role_entries(role_entries(&group.pins, class), &parameter.pin_numbers);
    let measurement = measure_role_numeric_entries(&entries, &parameter.key);
    let unit = if is_count_or_scale_key(&parameter.key) {
        parameter.unit.as_str()
    } else {
        template_unit
    };
    build_numeric_comparison_from_measurement(parameter, Some(&measurement), unit)
}

fn marker_candidate_detail(group: &FcFootprintGroup, analysis: &GeometryAnalysis) -> String {
    analysis
        .marker_candidates
        .iter()
        .filter_map(|index| group.package_geometry.get(*index))
        .map(|object| object.id.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

fn build_marker_enum_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    analysis: &GeometryAnalysis,
) -> FcComparison {
    let expected_text = parameter.expected_text.trim().to_string();
    let expected_tokens: Vec<String> = split_tokens(&expected_text)
        .into_iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    let marker = analysis
        .marker_index
        .and_then(|index| group.package_geometry.get(index));
    let measured_text = marker
        .map(|object| if object.is_circle { "circle" } else { "marker" }.to_string())
        .unwrap_or_default();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_ENUM.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        measured_text: measured_text.clone(),
        measured_display: measured_text.clone(),
        ..FcComparison::default()
    };
    if expected_tokens.is_empty() {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    }
    if analysis.marker_ambiguous {
        comparison.status = "review".to_string();
        comparison.auto_status = "review".to_string();
        comparison.reason_code = "ambiguous_silkscreen_marker".to_string();
        comparison.reason_detail = marker_candidate_detail(group, analysis);
        return comparison;
    }
    if marker.is_none() {
        if analysis.marker_missing_reason == "pin1_unavailable" {
            comparison.status = "unable".to_string();
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = "pin1_unavailable".to_string();
        } else if analysis.marker_missing_reason == "selector_unmatched" {
            comparison.status = "review".to_string();
            comparison.auto_status = "review".to_string();
            comparison.reason_code = "selector_unmatched".to_string();
            comparison.reason_detail = parameter.marker_selector.clone();
        } else {
            comparison.status = "fail".to_string();
            comparison.auto_status = "fail".to_string();
            comparison.reason_code = "missing_geometry".to_string();
            comparison.reason_detail = "pin1_marker".to_string();
        }
        comparison.instance_results.push(FcInstanceResult {
            label: "pin1_marker".to_string(),
            expected_text: expected_text.clone(),
            measured_text,
            status: comparison.status.clone(),
            reason_code: comparison.reason_code.clone(),
            reason_detail: comparison.reason_detail.clone(),
            ..FcInstanceResult::default()
        });
        return comparison;
    }
    let actual = marker
        .map(|object| if object.is_circle { "circle" } else { "marker" }.to_string())
        .unwrap_or_default();
    if expected_tokens.iter().any(|token| token == &actual) {
        comparison.status = "pass".to_string();
        comparison.auto_status = "pass".to_string();
    } else {
        comparison.status = "fail".to_string();
        comparison.auto_status = "fail".to_string();
        comparison.reason_code = "pin1_marker_type_mismatch".to_string();
    }
    comparison.instance_results.push(FcInstanceResult {
        label: "pin1_marker".to_string(),
        expected_text: expected_text.clone(),
        measured_text: actual,
        status: comparison.status.clone(),
        reason_code: comparison.reason_code.clone(),
        reason_detail: comparison.reason_detail.clone(),
        ..FcInstanceResult::default()
    });
    comparison
}

fn build_marker_numeric_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template_unit: &str,
    analysis: &GeometryAnalysis,
) -> FcComparison {
    if !numeric_parameter_configured(parameter) {
        return build_builtin_numeric_comparison(parameter, group, template_unit);
    }
    if analysis.marker_ambiguous {
        let mut comparison = build_configured_numeric_failure_comparison(
            parameter,
            template_unit,
            "review",
            "ambiguous_silkscreen_marker",
            &marker_candidate_detail(group, analysis),
        );
        comparison.measured_display = "—".to_string();
        return comparison;
    }
    if analysis.marker_index.is_none() {
        let (status, code, detail) = match analysis.marker_missing_reason.as_str() {
            "pin1_unavailable" => ("unable", "pin1_unavailable", String::new()),
            "selector_unmatched" => (
                "review",
                "selector_unmatched",
                parameter.marker_selector.clone(),
            ),
            _ => ("fail", "missing_geometry", "pin1_marker".to_string()),
        };
        let comparison =
            build_configured_numeric_failure_comparison(parameter, template_unit, status, code, &detail);
        return comparison;
    }
    build_builtin_numeric_comparison(parameter, group, template_unit)
}

fn build_model3d_boolean_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
) -> FcComparison {
    let expected = parameter.expected_bool;
    let expected_text = expected.map(bool_text).unwrap_or_default();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_BOOLEAN.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        ..FcComparison::default()
    };
    let Some(expected) = expected else {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    };
    if !group.model3d.available {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = if group.model3d.reason_code.trim().is_empty() {
            "model3d_unavailable".to_string()
        } else {
            group.model3d.reason_code.clone()
        };
        comparison.reason_detail = group.model3d.reason_detail.clone();
        return comparison;
    }
    let actual = group.model3d.present;
    comparison.measured_text = bool_text(actual);
    comparison.measured_display = comparison.measured_text.clone();
    if actual == expected {
        comparison.status = "pass".to_string();
        comparison.auto_status = "pass".to_string();
    } else {
        comparison.status = "fail".to_string();
        comparison.auto_status = "fail".to_string();
        comparison.reason_code = if expected {
            "missing_geometry".to_string()
        } else {
            "unexpected_model3d".to_string()
        };
    }
    comparison
}

fn build_model3d_numeric_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template_unit: &str,
) -> FcComparison {
    let unit = if matches!(parameter.key.as_str(), "model3dRotation" | "model3dScale") {
        if parameter.unit.is_empty() {
            if parameter.key == "model3dRotation" {
                "deg".to_string()
            } else {
                String::new()
            }
        } else {
            parameter.unit.clone()
        }
    } else {
        template_unit.to_string()
    };
    if !numeric_parameter_configured(parameter) {
        return build_configured_numeric_failure_comparison(
            parameter,
            &unit,
            "not_checked",
            "not_configured",
            "",
        );
    }
    if !group.model3d.available {
        return build_configured_numeric_failure_comparison(
            parameter,
            &unit,
            "unable",
            if group.model3d.reason_code.trim().is_empty() {
                "model3d_unavailable"
            } else {
                &group.model3d.reason_code
            },
            &group.model3d.reason_detail,
        );
    }
    if !group.model3d.present {
        return build_configured_numeric_failure_comparison(
            parameter,
            &unit,
            "fail",
            "missing_geometry",
            "model3d",
        );
    }
    let raw_value = match parameter.key.as_str() {
        "model3dEnvelopeX" => group.model3d.envelope_x_mm,
        "model3dEnvelopeY" => group.model3d.envelope_y_mm,
        "model3dEnvelopeZ" => group.model3d.envelope_z_mm,
        "model3dOffsetX" => group.model3d.offset_x_mm,
        "model3dOffsetY" => group.model3d.offset_y_mm,
        "model3dOffsetZ" => group.model3d.offset_z_mm,
        "model3dRotation" => group.model3d.rotation_deg,
        "model3dScale" => group.model3d.scale,
        _ => None,
    };
    let Some(raw_value) = raw_value.filter(|value| value.is_finite()) else {
        return build_configured_numeric_failure_comparison(
            parameter,
            &unit,
            "unable",
            "model3d_unparseable",
            &parameter.key,
        );
    };
    let factor = conversion_factor_to_unit(&unit);
    let value = if matches!(parameter.key.as_str(), "model3dRotation" | "model3dScale") {
        raw_value
    } else {
        raw_value * factor
    };
    let measured = Ok(NumericMeasured {
        min: value,
        max: value,
        median: value,
        dominant: None,
        min_label: "model3d".to_string(),
        max_label: "model3d".to_string(),
        uncertain: false,
        uncertain_reason_code: String::new(),
        uncertain_reason_detail: String::new(),
    });
    build_numeric_comparison(
        &parameter.key,
        &comparison_label(parameter),
        "auto",
        &unit,
        parameter.expected,
        parameter.tolerance,
        parameter.min,
        parameter.max,
        measured,
    )
}

struct SampleEvaluation {
    measured_display: f64,
    status: String,
    reason_code: String,
    delta: Option<f64>,
    over_limit: Option<f64>,
}

fn evaluate_numeric_sample(value: f64, parameter: &FcParameter, unit: &str) -> SampleEvaluation {
    let precision = unit_precision(unit);
    if !numeric_parameter_configured(parameter) {
        return SampleEvaluation {
            measured_display: round_to_precision(value, precision),
            status: "not_checked".to_string(),
            reason_code: "not_configured".to_string(),
            delta: None,
            over_limit: None,
        };
    }
    let range_configured = parameter.min.is_some() && parameter.max.is_some();
    let (lower, upper, target) = if range_configured {
        let min_value = parameter.min.unwrap_or(0.0);
        let max_value = parameter.max.unwrap_or(0.0);
        (min_value, max_value, (min_value + max_value) / 2.0)
    } else {
        let nominal = parameter.expected.unwrap_or(0.0);
        let tolerance_value = parameter.tolerance.unwrap_or(0.0);
        (nominal - tolerance_value, nominal + tolerance_value, nominal)
    };
    let lower_scaled = round_scaled(lower, precision);
    let upper_scaled = round_scaled(upper, precision);
    let target_scaled = round_scaled(target, precision);
    let value_scaled = round_scaled(value, precision);
    let low_excess = (lower_scaled - value_scaled).max(0);
    let high_excess = (value_scaled - upper_scaled).max(0);
    let out_low = value_scaled < lower_scaled;
    let out_high = value_scaled > upper_scaled;
    let delta_scaled = value_scaled - target_scaled;
    if out_low || out_high {
        let over = low_excess.max(high_excess);
        return SampleEvaluation {
            measured_display: scaled_display(value_scaled, precision),
            status: "fail".to_string(),
            reason_code: "out_of_tolerance".to_string(),
            delta: Some(scaled_display(delta_scaled, precision)),
            over_limit: Some(scaled_display(over, precision)),
        };
    }
    if upper_scaled > lower_scaled
        && (value_scaled == lower_scaled || value_scaled == upper_scaled)
    {
        return SampleEvaluation {
            measured_display: scaled_display(value_scaled, precision),
            status: "review".to_string(),
            reason_code: "boundary_value".to_string(),
            delta: Some(scaled_display(delta_scaled, precision)),
            over_limit: Some(0.0),
        };
    }
    SampleEvaluation {
        measured_display: scaled_display(value_scaled, precision),
        status: "pass".to_string(),
        reason_code: String::new(),
        delta: Some(scaled_display(delta_scaled, precision)),
        over_limit: Some(0.0),
    }
}

fn format_sample_value(value: f64, unit: &str) -> String {
    let precision = unit_precision(unit);
    let suffix = if unit.trim().is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    format!("{}{}", format_precision(value, precision), suffix)
}

fn summarize_instance_status(results: &[FcInstanceResult]) -> (String, String, String, String) {
    let status = aggregate_status(results.iter().map(|item| item.status.clone()));
    let worst = results
        .iter()
        .max_by_key(|item| status_rank(&item.status))
        .cloned();
    match worst {
        Some(entry) => (
            status,
            entry.reason_code,
            entry.reason_detail,
            entry.label,
        ),
        None => (status, String::new(), String::new(), String::new()),
    }
}

fn build_refdes_numeric_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template_unit: &str,
) -> FcComparison {
    let measurement = group
        .measurements
        .iter()
        .find(|item| item.key == parameter.key);
    let mut comparison =
        build_numeric_comparison_from_measurement(parameter, measurement, template_unit);
    let unit = template_unit;
    let factor = conversion_factor_to_unit(unit);
    let (samples, _invalid, _no_texts, _pad_count) = if parameter.key == "refdesPadClearance" {
        let (samples, invalid, pad_count, no_texts) = refdes_pad_clearance_samples(group);
        (samples, invalid, no_texts, pad_count)
    } else {
        let (samples, invalid, no_texts) = refdes_text_numeric_samples(group, &parameter.key);
        (samples, invalid, no_texts, 0)
    };
    for sample in samples {
        let value = sample.value * factor;
        let evaluation = evaluate_numeric_sample(value, parameter, unit);
        let layer = sample
            .label
            .split_once('@')
            .map(|(_, layer)| layer.to_string())
            .unwrap_or_default();
        comparison.instance_results.push(FcInstanceResult {
            label: sample.label,
            layer,
            expected_text: comparison.expected_display.clone(),
            measured_text: format_sample_value(evaluation.measured_display, unit),
            measured_x: Some(evaluation.measured_display),
            delta: evaluation.delta,
            over_limit: evaluation.over_limit,
            status: evaluation.status,
            reason_code: evaluation.reason_code,
            reason_detail: String::new(),
            ..FcInstanceResult::default()
        });
    }
    if !comparison.instance_results.is_empty() {
        let (status, code, detail, worst_label) =
            summarize_instance_status(&comparison.instance_results);
        if comparison.expected.is_some()
            || (comparison.min.is_some() && comparison.max.is_some())
        {
            comparison.worst_label = worst_label;
            if !matches!(comparison.status.as_str(), "unable" | "not_checked") {
                comparison.auto_status = status.clone();
                comparison.status = status;
                if !code.is_empty() {
                    comparison.reason_code = code;
                    comparison.reason_detail = detail;
                }
            }
        }
    }
    comparison
}

fn build_refdes_presence_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    family: &str,
) -> FcComparison {
    let expected = parameter.expected_bool;
    let expected_text = expected.map(bool_text).unwrap_or_default();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_BOOLEAN.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        ..FcComparison::default()
    };
    let Some(expected) = expected else {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    };
    if group.instances.is_empty() {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = "no_instances".to_string();
        return comparison;
    }
    let mut results: Vec<FcInstanceResult> = Vec::new();
    for instance in &group.instances {
        let expected_layer = expected_refdes_layer(instance, family);
        let family_texts: Vec<&FcTextObject> = instance
            .texts
            .iter()
            .filter(|text| refdes_text_family(&text.layer) == Some(family))
            .collect();
        let has_expected_layer = family_texts
            .iter()
            .any(|text| text.layer.eq_ignore_ascii_case(&expected_layer));
        let wrong_layers: Vec<String> = family_texts
            .iter()
            .filter(|text| !text.layer.eq_ignore_ascii_case(&expected_layer))
            .map(|text| text.layer.clone())
            .collect();
        let (status, code, detail) = if expected {
            if has_expected_layer {
                ("pass".to_string(), String::new(), String::new())
            } else if !wrong_layers.is_empty() {
                (
                    "fail".to_string(),
                    "refdes_layer_mismatch".to_string(),
                    join_limited(&wrong_layers, 8),
                )
            } else {
                (
                    "fail".to_string(),
                    "missing_refdes".to_string(),
                    expected_layer.clone(),
                )
            }
        } else if !family_texts.is_empty() {
            (
                "fail".to_string(),
                "unexpected_refdes".to_string(),
                family_texts
                    .iter()
                    .map(|text| text.layer.clone())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        } else {
            ("pass".to_string(), String::new(), String::new())
        };
        results.push(FcInstanceResult {
            label: instance.refdes.clone(),
            layer: expected_layer,
            expected_text: expected_text.clone(),
            measured_text: bool_text(has_expected_layer),
            status,
            reason_code: code,
            reason_detail: detail,
            ..FcInstanceResult::default()
        });
    }
    let fail_count = results.iter().filter(|item| item.status == "fail").count();
    let present_count = results
        .iter()
        .filter(|item| item.measured_text == "true")
        .count();
    comparison.instance_results = results;
    comparison.measured_text = if present_count == 0 || present_count == group.instances.len() {
        bool_text(present_count == group.instances.len())
    } else {
        format!("{present_count}/{} present", group.instances.len())
    };
    comparison.measured_display = comparison.measured_text.clone();
    let (status, mut code, mut detail, worst_label) =
        summarize_instance_status(&comparison.instance_results);
    if fail_count > 1 {
        let failing: Vec<String> = comparison
            .instance_results
            .iter()
            .filter(|item| item.status == "fail")
            .map(|item| item.label.clone())
            .collect();
        code = "multiple_refdes_failures".to_string();
        detail = join_limited(&failing, 12);
    }
    comparison.status = status.clone();
    comparison.auto_status = status;
    comparison.reason_code = code;
    comparison.reason_detail = detail;
    comparison.worst_label = worst_label;
    comparison
}

fn build_refdes_matches_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
) -> FcComparison {
    let expected = parameter.expected_bool;
    let expected_text = expected.map(bool_text).unwrap_or_default();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_BOOLEAN.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        ..FcComparison::default()
    };
    let Some(expected) = expected else {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    };
    if group.instances.is_empty() {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = "no_instances".to_string();
        return comparison;
    }
    let mut results: Vec<FcInstanceResult> = Vec::new();
    for instance in &group.instances {
        let texts: Vec<&FcTextObject> = instance
            .texts
            .iter()
            .filter(|text| refdes_text_family(&text.layer).is_some())
            .collect();
        if texts.is_empty() {
            results.push(FcInstanceResult {
                label: instance.refdes.clone(),
                expected_text: instance.refdes.clone(),
                measured_text: "none".to_string(),
                status: "fail".to_string(),
                reason_code: "missing_refdes".to_string(),
                ..FcInstanceResult::default()
            });
            continue;
        }
        let mut failure: Option<(String, String)> = None;
        for text in &texts {
            if !text_layer_matches_side(text, instance) {
                failure = Some(("refdes_layer_mismatch".to_string(), text.layer.clone()));
                break;
            }
            if text.text.trim() != instance.refdes.trim() {
                failure = Some((
                    "refdes_text_mismatch".to_string(),
                    format!("{} @ {}", text.text.trim(), text.layer),
                ));
                break;
            }
        }
        let actual_ok = failure.is_none();
        let (status, code, detail) = if actual_ok == expected {
            ("pass".to_string(), String::new(), String::new())
        } else if actual_ok {
            (
                "fail".to_string(),
                "unexpected_refdes".to_string(),
                String::new(),
            )
        } else {
            let (code, detail) = failure.unwrap_or_else(|| ("missing_refdes".to_string(), String::new()));
            ("fail".to_string(), code, detail)
        };
        let measured_text = texts
            .iter()
            .map(|text| {
                let short = text
                    .layer
                    .strip_prefix("REF DES/")
                    .unwrap_or(&text.layer);
                format!("{} @ {}", text.text.trim(), short)
            })
            .collect::<Vec<_>>()
            .join("; ");
        results.push(FcInstanceResult {
            label: instance.refdes.clone(),
            layer: texts
                .first()
                .map(|text| text.layer.clone())
                .unwrap_or_default(),
            expected_text: instance.refdes.clone(),
            measured_text,
            status,
            reason_code: code,
            reason_detail: detail,
            ..FcInstanceResult::default()
        });
    }
    let fail_count = results.iter().filter(|item| item.status == "fail").count();
    comparison.measured_text = bool_text(fail_count == 0);
    comparison.measured_display = comparison.measured_text.clone();
    comparison.instance_results = results;
    let (status, mut code, mut detail, worst_label) =
        summarize_instance_status(&comparison.instance_results);
    if fail_count > 1 {
        let failing: Vec<String> = comparison
            .instance_results
            .iter()
            .filter(|item| item.status == "fail")
            .map(|item| item.label.clone())
            .collect();
        code = "multiple_refdes_failures".to_string();
        detail = join_limited(&failing, 12);
    }
    comparison.status = status.clone();
    comparison.auto_status = status;
    comparison.reason_code = code;
    comparison.reason_detail = detail;
    comparison.worst_label = worst_label;
    comparison
}

fn build_refdes_inside_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    analysis: &GeometryAnalysis,
) -> FcComparison {
    let expected = parameter.expected_bool;
    let expected_text = expected.map(bool_text).unwrap_or_default();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_BOOLEAN.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        ..FcComparison::default()
    };
    let Some(expected) = expected else {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    };
    if group.instances.is_empty() {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = "no_instances".to_string();
        return comparison;
    }
    let place_bbox = analysis.place_bound_bbox.as_ref();
    let mut results: Vec<FcInstanceResult> = Vec::new();
    for instance in &group.instances {
        let texts: Vec<&FcTextObject> = instance
            .texts
            .iter()
            .filter(|text| refdes_text_family(&text.layer).is_some())
            .collect();
        if texts.is_empty() {
            results.push(FcInstanceResult {
                label: instance.refdes.clone(),
                expected_text: expected_text.clone(),
                measured_text: "false".to_string(),
                status: "fail".to_string(),
                reason_code: "missing_refdes".to_string(),
                ..FcInstanceResult::default()
            });
            continue;
        }
        let Some(place_bbox) = place_bbox else {
            results.push(FcInstanceResult {
                label: instance.refdes.clone(),
                expected_text: expected_text.clone(),
                measured_text: "false".to_string(),
                status: "fail".to_string(),
                reason_code: "missing_geometry".to_string(),
                reason_detail: "place_bound".to_string(),
                ..FcInstanceResult::default()
            });
            continue;
        };
        if texts.iter().any(|text| text.bbox.is_none()) {
            results.push(FcInstanceResult {
                label: instance.refdes.clone(),
                expected_text: expected_text.clone(),
                measured_text: "false".to_string(),
                status: "review".to_string(),
                reason_code: "measurement_uncertain".to_string(),
                reason_detail: "refdes_bbox_unavailable".to_string(),
                ..FcInstanceResult::default()
            });
            continue;
        }
        let inside = texts
            .iter()
            .all(|text| text.bbox.as_ref().is_some_and(|bbox| place_bbox.contains_bbox(bbox, 0.01)));
        let (status, code) = if inside == expected {
            ("pass".to_string(), String::new())
        } else if expected {
            ("fail".to_string(), "refdes_outside_place_bound".to_string())
        } else {
            ("fail".to_string(), "unexpected_refdes".to_string())
        };
        results.push(FcInstanceResult {
            label: instance.refdes.clone(),
            layer: texts
                .first()
                .map(|text| text.layer.clone())
                .unwrap_or_default(),
            expected_text: expected_text.clone(),
            measured_text: bool_text(inside),
            status,
            reason_code: code,
            ..FcInstanceResult::default()
        });
    }
    let fail_count = results.iter().filter(|item| item.status == "fail").count();
    comparison.measured_text = bool_text(results.iter().all(|item| item.measured_text == "true"));
    comparison.measured_display = comparison.measured_text.clone();
    comparison.instance_results = results;
    let (status, mut code, mut detail, worst_label) =
        summarize_instance_status(&comparison.instance_results);
    if fail_count > 1 {
        let failing: Vec<String> = comparison
            .instance_results
            .iter()
            .filter(|item| item.status == "fail")
            .map(|item| item.label.clone())
            .collect();
        code = "multiple_refdes_failures".to_string();
        detail = join_limited(&failing, 12);
    }
    comparison.status = status.clone();
    comparison.auto_status = status;
    comparison.reason_code = code;
    comparison.reason_detail = detail;
    comparison.worst_label = worst_label;
    comparison
}

fn build_refdes_rotation_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
) -> FcComparison {
    let expected_text = parameter.expected_text.trim().to_string();
    let expected_tokens: Vec<String> = split_tokens(&expected_text)
        .into_iter()
        .map(|token| {
            token
                .parse::<f64>()
                .map(|value| format_angle_token(normalize_angle(value)))
                .unwrap_or_else(|_| token.to_ascii_lowercase())
        })
        .collect();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_ENUM.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        ..FcComparison::default()
    };
    if expected_tokens.is_empty() {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    }
    let entries = refdes_text_entries(group);
    if entries.is_empty() {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = "no_refdes_text".to_string();
        return comparison;
    }
    let mut results: Vec<FcInstanceResult> = Vec::new();
    let mut tokens: Vec<String> = Vec::new();
    for (instance, text) in entries {
        let token = format_angle_token(normalize_angle(text.rotation_deg));
        if !tokens.iter().any(|existing| existing == &token) {
            tokens.push(token.clone());
        }
        let pass = expected_tokens.iter().any(|expected| expected == &token);
        results.push(FcInstanceResult {
            label: refdes_text_label(instance, text),
            layer: text.layer.clone(),
            expected_text: expected_text.clone(),
            measured_text: token,
            status: if pass { "pass".to_string() } else { "fail".to_string() },
            reason_code: if pass {
                String::new()
            } else {
                "refdes_rotation_mismatch".to_string()
            },
            ..FcInstanceResult::default()
        });
    }
    tokens.sort_by(|a, b| {
        let na = a.parse::<f64>().unwrap_or(0.0);
        let nb = b.parse::<f64>().unwrap_or(0.0);
        na.total_cmp(&nb)
    });
    let measured_text = tokens.join(",");
    comparison.measured_text = measured_text.clone();
    comparison.measured_display = measured_text;
    comparison.instance_results = results;
    let fail_count = comparison
        .instance_results
        .iter()
        .filter(|item| item.status == "fail")
        .count();
    let (status, mut code, mut detail, worst_label) =
        summarize_instance_status(&comparison.instance_results);
    if fail_count > 1 {
        let failing: Vec<String> = comparison
            .instance_results
            .iter()
            .filter(|item| item.status == "fail")
            .map(|item| item.label.clone())
            .collect();
        code = "multiple_refdes_failures".to_string();
        detail = join_limited(&failing, 12);
    }
    comparison.status = status.clone();
    comparison.auto_status = status;
    comparison.reason_code = code;
    comparison.reason_detail = detail;
    comparison.worst_label = worst_label;
    comparison
}

fn build_refdes_placement_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    analysis: &GeometryAnalysis,
) -> FcComparison {
    let expected_text = parameter.expected_text.trim().to_string();
    let expected_tokens: Vec<String> = split_tokens(&expected_text)
        .into_iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_ENUM.to_string(),
        source: "auto".to_string(),
        unit: String::new(),
        expected_text: expected_text.clone(),
        expected_display: expected_text.clone(),
        ..FcComparison::default()
    };
    if expected_tokens.is_empty() {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    }
    if group.instances.is_empty() {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = "no_instances".to_string();
        return comparison;
    }
    let place_bbox = analysis.place_bound_bbox.as_ref();
    let mut results: Vec<FcInstanceResult> = Vec::new();
    for instance in &group.instances {
        let texts: Vec<&FcTextObject> = instance
            .texts
            .iter()
            .filter(|text| refdes_text_family(&text.layer).is_some())
            .collect();
        if texts.is_empty() {
            results.push(FcInstanceResult {
                label: instance.refdes.clone(),
                expected_text: expected_text.clone(),
                measured_text: "none".to_string(),
                status: "fail".to_string(),
                reason_code: "missing_refdes".to_string(),
                ..FcInstanceResult::default()
            });
            continue;
        }
        let Some(place_bbox) = place_bbox else {
            results.push(FcInstanceResult {
                label: instance.refdes.clone(),
                expected_text: expected_text.clone(),
                measured_text: "unknown".to_string(),
                status: "fail".to_string(),
                reason_code: "missing_geometry".to_string(),
                reason_detail: "place_bound".to_string(),
                ..FcInstanceResult::default()
            });
            continue;
        };
        if texts.iter().any(|text| text.bbox.is_none()) {
            results.push(FcInstanceResult {
                label: instance.refdes.clone(),
                expected_text: expected_text.clone(),
                measured_text: "unknown".to_string(),
                status: "review".to_string(),
                reason_code: "measurement_uncertain".to_string(),
                reason_detail: "refdes_bbox_unavailable".to_string(),
                ..FcInstanceResult::default()
            });
            continue;
        }
        let inside = texts
            .iter()
            .all(|text| text.bbox.as_ref().is_some_and(|bbox| place_bbox.contains_bbox(bbox, 0.01)));
        let actual = if inside { "inside" } else { "outside" };
        let pass = expected_tokens.iter().any(|token| token == actual);
        results.push(FcInstanceResult {
            label: instance.refdes.clone(),
            expected_text: expected_text.clone(),
            measured_text: actual.to_string(),
            status: if pass { "pass".to_string() } else { "fail".to_string() },
            reason_code: if pass {
                String::new()
            } else if actual == "outside" {
                "refdes_outside_place_bound".to_string()
            } else {
                "refdes_placement_mismatch".to_string()
            },
            ..FcInstanceResult::default()
        });
    }
    let actual_tokens: Vec<String> = results
        .iter()
        .map(|item| item.measured_text.clone())
        .filter(|value| value == "inside" || value == "outside")
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    comparison.measured_text = actual_tokens.join(",");
    comparison.measured_display = comparison.measured_text.clone();
    let fail_count = results
        .iter()
        .filter(|item| item.status == "fail")
        .count();
    comparison.instance_results = results;
    let (status, mut code, mut detail, worst_label) =
        summarize_instance_status(&comparison.instance_results);
    if fail_count > 1 {
        let failing: Vec<String> = comparison
            .instance_results
            .iter()
            .filter(|item| item.status == "fail")
            .map(|item| item.label.clone())
            .collect();
        code = "multiple_refdes_failures".to_string();
        detail = join_limited(&failing, 12);
    }
    comparison.status = status.clone();
    comparison.auto_status = status;
    comparison.reason_code = code;
    comparison.reason_detail = detail;
    comparison.worst_label = worst_label;
    comparison
}


fn format_point_text(x: f64, y: f64, unit: &str, precision: f64) -> String {
    let suffix = if unit.trim().is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    format!(
        "({}, {}){}",
        format_precision(x, precision),
        format_precision(y, precision),
        suffix
    )
}

fn format_point_target_expected(target: &FcPointTarget, unit: &str) -> String {
    let precision = unit_precision(unit);
    let x = target.expected_x.unwrap_or(0.0);
    let y = target.expected_y.unwrap_or(0.0);
    let coords = format_point_text(x, y, unit, precision);
    let mut tol_parts: Vec<String> = Vec::new();
    if target.tolerance_x.is_some() || target.tolerance_y.is_some() {
        let tx = target.tolerance_x.unwrap_or(0.0);
        let ty = target.tolerance_y.unwrap_or(0.0);
        tol_parts.push(format!(
            "({}, {})",
            format_precision(tx, precision),
            format_precision(ty, precision)
        ));
    }
    if let Some(radial) = target.radial_tolerance {
        tol_parts.push(format!("R {}", format_precision(radial, precision)));
    }
    if tol_parts.is_empty() {
        coords
    } else {
        let suffix = if unit.trim().is_empty() {
            String::new()
        } else {
            format!(" {unit}")
        };
        format!("{coords} ± {}{suffix}", tol_parts.join(" / "))
    }
}

fn resolve_datum_point(
    group: &FcFootprintGroup,
    analysis: &GeometryAnalysis,
    datum_raw: &str,
) -> Result<(f64, f64), (String, String)> {
    let datum = datum_raw.trim().to_ascii_lowercase();
    match datum.as_str() {
        "origin" => Ok((0.0, 0.0)),
        "body_center" => analysis
            .assembly_bbox
            .as_ref()
            .or(analysis.place_bound_bbox.as_ref())
            .map(|bbox| bbox.center())
            .ok_or(("datum_unavailable".to_string(), "body_center".to_string())),
        "place_bound_center" => analysis
            .place_bound_bbox
            .as_ref()
            .map(|bbox| bbox.center())
            .ok_or(("datum_unavailable".to_string(), "place_bound_center".to_string())),
        "assembly_center" => analysis
            .assembly_bbox
            .as_ref()
            .map(|bbox| bbox.center())
            .ok_or(("datum_unavailable".to_string(), "assembly_center".to_string())),
        "pin1" => analysis
            .pin1_point
            .ok_or(("datum_unavailable".to_string(), "pin1".to_string())),
        "pad_array_center" => {
            let mut selected: Vec<&FcPin> = group
                .pins
                .iter()
                .filter(|pin| pin.pad_class == FC_PAD_CLASS_PERIPHERAL)
                .collect();
            if selected.is_empty() {
                selected = group.pins.iter().filter(|pin| is_electrical_pin(pin)).collect();
            }
            if selected.is_empty() {
                return Err(("datum_unavailable".to_string(), "pad_array_center".to_string()));
            }
            let mut min_x = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for pin in selected {
                min_x = min_x.min(pin.local_x_mm);
                max_x = max_x.max(pin.local_x_mm);
                min_y = min_y.min(pin.local_y_mm);
                max_y = max_y.max(pin.local_y_mm);
            }
            Ok(((min_x + max_x) / 2.0, (min_y + max_y) / 2.0))
        }
        _ => {
            if let Some(pin_selector) = datum.strip_prefix("pin:") {
                let selector = pin_selector.trim();
                if !selector.is_empty() {
                    let set = pin_selector_set(&[selector.to_string()]);
                    for (index, pin) in group.pins.iter().enumerate() {
                        if pin_matches_selector(&set, pin, index) {
                            return Ok((pin.local_x_mm, pin.local_y_mm));
                        }
                    }
                }
            }
            Err(("datum_unavailable".to_string(), datum))
        }
    }
}

fn evaluate_point_target(
    label: String,
    layer: String,
    measured_mm: (f64, f64),
    datum: (f64, f64),
    target: &FcPointTarget,
    unit: &str,
) -> FcInstanceResult {
    let precision = unit_precision(unit);
    let factor = conversion_factor_to_unit(unit);
    let measured_x = (measured_mm.0 - datum.0) * factor;
    let measured_y = (measured_mm.1 - datum.1) * factor;
    let expected_x = target.expected_x.unwrap_or(0.0);
    let expected_y = target.expected_y.unwrap_or(0.0);
    let expected_text = format_point_target_expected(target, unit);
    let measured_text = format_point_text(measured_x, measured_y, unit, precision);
    let measured_x_scaled = round_scaled(measured_x, precision);
    let measured_y_scaled = round_scaled(measured_y, precision);
    let expected_x_scaled = round_scaled(expected_x, precision);
    let expected_y_scaled = round_scaled(expected_y, precision);
    let dx_scaled = measured_x_scaled - expected_x_scaled;
    let dy_scaled = measured_y_scaled - expected_y_scaled;
    let mut failed = false;
    let mut boundary = false;
    let mut max_over_scaled = 0i64;
    if let Some(tolerance_x) = target.tolerance_x {
        let tolerance_scaled = round_scaled(tolerance_x, precision);
        let diff = dx_scaled.abs();
        if diff > tolerance_scaled {
            failed = true;
            max_over_scaled = max_over_scaled.max(diff - tolerance_scaled);
        } else if tolerance_scaled > 0 && diff == tolerance_scaled {
            boundary = true;
        }
    }
    if let Some(tolerance_y) = target.tolerance_y {
        let tolerance_scaled = round_scaled(tolerance_y, precision);
        let diff = dy_scaled.abs();
        if diff > tolerance_scaled {
            failed = true;
            max_over_scaled = max_over_scaled.max(diff - tolerance_scaled);
        } else if tolerance_scaled > 0 && diff == tolerance_scaled {
            boundary = true;
        }
    }
    if let Some(radial_tolerance) = target.radial_tolerance {
        let radial = ((measured_x - expected_x).powi(2)
            + (measured_y - expected_y).powi(2))
        .sqrt();
        let radial_scaled = round_scaled(radial, precision);
        let tolerance_scaled = round_scaled(radial_tolerance, precision);
        if radial_scaled > tolerance_scaled {
            failed = true;
            max_over_scaled = max_over_scaled.max(radial_scaled - tolerance_scaled);
        } else if tolerance_scaled > 0 && radial_scaled == tolerance_scaled {
            boundary = true;
        }
    }
    let (status, reason_code, reason_detail) = if failed {
        (
            "fail".to_string(),
            "position_out_of_tolerance".to_string(),
            format!(
                "dx={}, dy={}",
                format_sample_value(dx_scaled as f64 * precision, unit),
                format_sample_value(dy_scaled as f64 * precision, unit)
            ),
        )
    } else if boundary {
        (
            "review".to_string(),
            "boundary_value".to_string(),
            String::new(),
        )
    } else {
        ("pass".to_string(), String::new(), String::new())
    };
    let signed_delta_scaled = if dx_scaled.abs() >= dy_scaled.abs() {
        dx_scaled
    } else {
        dy_scaled
    };
    FcInstanceResult {
        label,
        layer,
        expected_text,
        measured_text,
        expected_x: Some(expected_x),
        expected_y: Some(expected_y),
        measured_x: Some(scaled_display(measured_x_scaled, precision)),
        measured_y: Some(scaled_display(measured_y_scaled, precision)),
        local_x: Some(scaled_display(
            round_scaled(measured_mm.0 * factor, precision),
            precision,
        )),
        local_y: Some(scaled_display(
            round_scaled(measured_mm.1 * factor, precision),
            precision,
        )),
        delta: Some(scaled_display(signed_delta_scaled, precision)),
        over_limit: Some(if max_over_scaled > 0 {
            scaled_display(max_over_scaled, precision)
        } else {
            0.0
        }),
        status,
        reason_code,
        reason_detail,
    }
}

fn build_point_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template_unit: &str,
    analysis: &GeometryAnalysis,
) -> FcComparison {
    let expected_display = if parameter.targets.len() == 1 {
        format_point_target_expected(&parameter.targets[0], template_unit)
    } else if parameter.targets.is_empty() {
        String::new()
    } else {
        parameter
            .targets
            .iter()
            .map(|target| format_point_target_expected(target, template_unit))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_POINT.to_string(),
        source: "auto".to_string(),
        unit: template_unit.to_string(),
        datum: parameter.datum.clone(),
        expected_text: expected_display.clone(),
        expected_display: expected_display.clone(),
        ..FcComparison::default()
    };
    if parameter.targets.is_empty() {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    }
    let datum = match resolve_datum_point(group, analysis, &parameter.datum) {
        Ok(point) => point,
        Err((code, detail)) => {
            comparison.status = "unable".to_string();
            comparison.auto_status = "unable".to_string();
            comparison.reason_code = code;
            comparison.reason_detail = detail;
            return comparison;
        }
    };
    let matches_marker = parameter.key == "pin1MarkerPosition";
    let matches_locating = parameter.key == "locatingHolePosition";
    let matches_mechanical = parameter.key == "mechanicalPinPosition";
    let mut results: Vec<FcInstanceResult> = Vec::new();
    if matches_marker {
        if analysis.marker_ambiguous {
            comparison.status = "review".to_string();
            comparison.auto_status = "review".to_string();
            comparison.reason_code = "ambiguous_silkscreen_marker".to_string();
            comparison.reason_detail = marker_candidate_detail(group, analysis);
            return comparison;
        }
        let Some(marker) = analysis
            .marker_index
            .and_then(|index| group.package_geometry.get(index))
        else {
            if analysis.marker_missing_reason == "pin1_unavailable" {
                comparison.status = "unable".to_string();
                comparison.auto_status = "unable".to_string();
                comparison.reason_code = "pin1_unavailable".to_string();
            } else if analysis.marker_missing_reason == "selector_unmatched" {
                comparison.status = "review".to_string();
                comparison.auto_status = "review".to_string();
                comparison.reason_code = "selector_unmatched".to_string();
                comparison.reason_detail = parameter.marker_selector.clone();
            } else {
                comparison.status = "fail".to_string();
                comparison.auto_status = "fail".to_string();
                comparison.reason_code = "missing_geometry".to_string();
                comparison.reason_detail = "pin1_marker".to_string();
            }
            return comparison;
        };
        let center = marker.bbox.center();
        for target in &parameter.targets {
            results.push(evaluate_point_target(
                "pin1_marker".to_string(),
                analysis.active_side.clone(),
                center,
                datum,
                target,
                template_unit,
            ));
        }
    } else if matches_locating || matches_mechanical {
        let class = if matches_locating {
            FC_PAD_CLASS_LOCATING_HOLE
        } else {
            FC_PAD_CLASS_MECHANICAL
        };
        let role = role_entries(&group.pins, class);
        for target in &parameter.targets {
            let matched = filter_role_entries(role.clone(), &target.pin_numbers);
            if matched.is_empty() {
                results.push(FcInstanceResult {
                    label: target.pin_numbers.join(", "),
                    layer: String::new(),
                    expected_text: format_point_target_expected(target, template_unit),
                    measured_text: "—".to_string(),
                    status: "unable".to_string(),
                    reason_code: "target_pin_not_found".to_string(),
                    ..FcInstanceResult::default()
                });
                continue;
            }
            for (index, pin) in matched {
                results.push(evaluate_point_target(
                    pin_display_label(pin, index),
                    String::new(),
                    (pin.local_x_mm, pin.local_y_mm),
                    datum,
                    target,
                    template_unit,
                ));
            }
        }
    } else {
        let all_pins: Vec<(usize, &FcPin)> = group.pins.iter().enumerate().collect();
        for target in &parameter.targets {
            let matched = if target.pin_numbers.is_empty() {
                all_pins.clone()
            } else {
                filter_role_entries(all_pins.clone(), &target.pin_numbers)
            };
            if matched.is_empty() {
                results.push(FcInstanceResult {
                    label: target.pin_numbers.join(", "),
                    layer: String::new(),
                    expected_text: format_point_target_expected(target, template_unit),
                    measured_text: "—".to_string(),
                    status: "unable".to_string(),
                    reason_code: "target_pin_not_found".to_string(),
                    ..FcInstanceResult::default()
                });
                continue;
            }
            for (index, pin) in matched {
                results.push(evaluate_point_target(
                    pin_display_label(pin, index),
                    String::new(),
                    (pin.local_x_mm, pin.local_y_mm),
                    datum,
                    target,
                    template_unit,
                ));
            }
        }
    }
    if results.is_empty() {
        comparison.status = "unable".to_string();
        comparison.auto_status = "unable".to_string();
        comparison.reason_code = "target_pin_not_found".to_string();
        return comparison;
    }
    let (status, code, detail, worst_label) = summarize_instance_status(&results);
    let worst = results
        .iter()
        .max_by_key(|item| status_rank(&item.status))
        .cloned()
        .unwrap_or_default();
    comparison.measured_display = if results.len() == 1 {
        results[0].measured_text.clone()
    } else {
        format!("{} (worst @ {})", worst.measured_text, worst.label)
    };
    comparison.measured_text = comparison.measured_display.clone();
    if results.len() > 1 {
        comparison.expected_display = expected_display;
    }
    comparison.delta = worst.delta;
    comparison.over_limit = worst.over_limit;
    comparison.worst_label = worst_label;
    comparison.status = status.clone();
    comparison.auto_status = status;
    comparison.reason_code = code;
    comparison.reason_detail = detail;
    comparison.instance_results = results;
    comparison
}

fn format_origin_offset_text(
    x: f64,
    y: f64,
    tolerance: f64,
    unit: &str,
    precision: f64,
) -> String {
    let coords = format_point_text(x, y, unit, precision);
    let suffix = if unit.trim().is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    format!(
        "{coords} ± {}{suffix}",
        format_precision(tolerance, precision)
    )
}

fn build_origin_convention_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template_unit: &str,
    analysis: &GeometryAnalysis,
) -> FcComparison {
    let expected_text = parameter.expected_text.trim().to_string();
    let expected_tokens = split_tokens(&expected_text);
    let precision = unit_precision(template_unit);
    let factor = conversion_factor_to_unit(template_unit);
    let tolerance = parameter.tolerance.unwrap_or(0.0);
    let tolerance_scaled = round_scaled(tolerance, precision);
    let mut comparison = FcComparison {
        key: parameter.key.clone(),
        label: comparison_label(parameter),
        kind: FC_KIND_ENUM.to_string(),
        source: "auto".to_string(),
        unit: template_unit.to_string(),
        expected_text: expected_text.clone(),
        expected_display: if expected_text.is_empty() {
            String::new()
        } else {
            format!(
                "{} ± {}{}",
                expected_text,
                format_precision(tolerance, precision),
                if template_unit.is_empty() {
                    String::new()
                } else {
                    format!(" {template_unit}")
                }
            )
        },
        ..FcComparison::default()
    };
    if expected_tokens.is_empty() {
        comparison.status = "not_checked".to_string();
        comparison.auto_status = "not_checked".to_string();
        comparison.reason_code = "not_configured".to_string();
        return comparison;
    }
    let mut results: Vec<FcInstanceResult> = Vec::new();
    for token in &expected_tokens {
        let expected_result = format_origin_offset_text(0.0, 0.0, tolerance, template_unit, precision);
        let anchor = match resolve_datum_point(group, analysis, token) {
            Ok(point) => point,
            Err(_) => {
                results.push(FcInstanceResult {
                    label: token.clone(),
                    expected_text: expected_result,
                    measured_text: "—".to_string(),
                    status: "fail".to_string(),
                    reason_code: "missing_geometry".to_string(),
                    reason_detail: token.clone(),
                    ..FcInstanceResult::default()
                });
                continue;
            }
        };
        let offset_x = anchor.0 * factor;
        let offset_y = anchor.1 * factor;
        let offset_x_scaled = round_scaled(offset_x, precision);
        let offset_y_scaled = round_scaled(offset_y, precision);
        let dx = offset_x_scaled.abs();
        let dy = offset_y_scaled.abs();
        let max_diff = dx.max(dy);
        let failed = max_diff > tolerance_scaled;
        let boundary = !failed && tolerance_scaled > 0 && max_diff == tolerance_scaled;
        let status = if failed {
            "fail"
        } else if boundary {
            "review"
        } else {
            "pass"
        };
        let reason_code = if failed {
            "origin_convention_mismatch"
        } else if boundary {
            "boundary_value"
        } else {
            ""
        };
        results.push(FcInstanceResult {
            label: token.clone(),
            layer: String::new(),
            expected_text: expected_result,
            measured_text: format_point_text(offset_x, offset_y, template_unit, precision),
            expected_x: Some(0.0),
            expected_y: Some(0.0),
            measured_x: Some(scaled_display(offset_x_scaled, precision)),
            measured_y: Some(scaled_display(offset_y_scaled, precision)),
            local_x: Some(scaled_display(offset_x_scaled, precision)),
            local_y: Some(scaled_display(offset_y_scaled, precision)),
            delta: Some(scaled_display(
                if dx >= dy {
                    offset_x_scaled
                } else {
                    offset_y_scaled
                },
                precision,
            )),
            over_limit: Some(if failed {
                scaled_display(max_diff - tolerance_scaled, precision)
            } else {
                0.0
            }),
            status: status.to_string(),
            reason_code: reason_code.to_string(),
            reason_detail: if failed {
                token.clone()
            } else {
                String::new()
            },
        });
    }
    let passing: Vec<String> = results
        .iter()
        .filter(|item| item.status == "pass")
        .map(|item| item.label.clone())
        .collect();
    comparison.measured_text = if passing.is_empty() {
        "none".to_string()
    } else {
        passing.join(",")
    };
    comparison.measured_display = comparison.measured_text.clone();
    let worst = results
        .iter()
        .max_by_key(|item| status_rank(&item.status))
        .cloned()
        .unwrap_or_default();
    let (status, code, detail, worst_label) = if !passing.is_empty() {
        (
            "pass".to_string(),
            String::new(),
            String::new(),
            passing[0].clone(),
        )
    } else if results.iter().any(|item| item.status == "review") {
        let boundary = results
            .iter()
            .find(|item| item.status == "review")
            .cloned()
            .unwrap_or_default();
        (
            "review".to_string(),
            "boundary_value".to_string(),
            String::new(),
            boundary.label,
        )
    } else {
        let failed = results
            .iter()
            .find(|item| item.status == "fail")
            .cloned()
            .unwrap_or_default();
        (
            "fail".to_string(),
            if failed.reason_code.is_empty() {
                "origin_convention_mismatch".to_string()
            } else {
                failed.reason_code.clone()
            },
            failed.reason_detail.clone(),
            failed.label,
        )
    };
    comparison.delta = worst.delta;
    comparison.over_limit = worst.over_limit;
    comparison.worst_label = worst_label;
    comparison.status = status.clone();
    comparison.auto_status = status;
    comparison.reason_code = code;
    comparison.reason_detail = detail;
    comparison.instance_results = results;
    comparison
}

fn build_origin_offset_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template: &FcTemplate,
    template_unit: &str,
    analysis: &GeometryAnalysis,
) -> FcComparison {
    let datum = if !parameter.datum.trim().is_empty() {
        parameter.datum.trim().to_ascii_lowercase()
    } else if let Some(convention) = template
        .parameters
        .iter()
        .find(|item| item.enabled && item.key == "originConvention")
        .and_then(|item| split_tokens(&item.expected_text).into_iter().next())
    {
        convention.to_ascii_lowercase()
    } else {
        "body_center".to_string()
    };
    let unit = template_unit;
    let precision = unit_precision(unit);
    let factor = conversion_factor_to_unit(unit);
    let anchor = match resolve_datum_point(group, analysis, &datum) {
        Ok(point) => point,
        Err((code, detail)) => {
            let measurement = unavailable_measurement(
                &parameter.key,
                "number",
                unit,
                &code,
                &detail,
                Vec::new(),
            );
            let mut comparison = build_numeric_comparison_from_measurement(
                parameter,
                Some(&measurement),
                unit,
            );
            comparison.datum = datum;
            return comparison;
        }
    };
    let raw = if parameter.key == "originOffsetX" {
        anchor.0
    } else {
        anchor.1
    };
    let value = raw * factor;
    let measured = Ok(NumericMeasured {
        min: value,
        max: value,
        median: value,
        dominant: None,
        min_label: datum.clone(),
        max_label: datum.clone(),
        uncertain: false,
        uncertain_reason_code: String::new(),
        uncertain_reason_detail: String::new(),
    });
    let mut comparison = build_numeric_comparison(
        &parameter.key,
        &comparison_label(parameter),
        "auto",
        unit,
        parameter.expected,
        parameter.tolerance,
        parameter.min,
        parameter.max,
        measured,
    );
    comparison.datum = datum.clone();
    let evaluated = evaluate_numeric_sample(value, parameter, unit);
    comparison.instance_results.push(FcInstanceResult {
        label: datum.clone(),
        layer: String::new(),
        expected_text: comparison.expected_display.clone(),
        measured_text: format_sample_value(evaluated.measured_display, unit),
        measured_x: Some(round_to_precision(value, precision)),
        local_x: Some(round_to_precision(anchor.0 * factor, precision)),
        local_y: Some(round_to_precision(anchor.1 * factor, precision)),
        delta: evaluated.delta,
        over_limit: evaluated.over_limit,
        status: evaluated.status.clone(),
        reason_code: evaluated.reason_code.clone(),
        ..FcInstanceResult::default()
    });
    comparison
}


fn validate_override_input(entry: &FcOverrideInput, key: &str) -> CommandResult<()> {
    let status = trim_lower(&entry.status);
    if !FC_OVERRIDE_STATUSES.contains(&status.as_str()) {
        return Err(fc_error(
            "FC_OVERRIDE_INVALID",
            "Manual comparison override status is invalid.",
            format!("{key}: {}", entry.status),
        ));
    }
    let reason = entry.reason.trim();
    if reason.is_empty() {
        return Err(fc_error(
            "FC_OVERRIDE_INVALID",
            "Manual comparison override requires a reason.",
            key.to_string(),
        ));
    }
    if char_count(reason) > FC_MAX_NOTES_CHARS {
        return Err(fc_error(
            "FC_OVERRIDE_INVALID",
            "Manual comparison override reason is too long.",
            key.to_string(),
        ));
    }
    Ok(())
}

fn apply_override_to_comparison(
    comparison: &mut FcComparison,
    override_map: Option<&HashMap<String, FcOverrideInput>>,
) {
    let Some(map) = override_map else {
        return;
    };
    let Some(entry) = map.get(&comparison.key) else {
        return;
    };
    let status = trim_lower(&entry.status);
    let reason = entry.reason.trim().to_string();
    comparison.overridden = Some(FcOverrideApplied {
        status: status.clone(),
        reason,
    });
    comparison.status = status;
}


fn build_parameter_comparison(
    parameter: &FcParameter,
    group: &FcFootprintGroup,
    template: &FcTemplate,
    analysis: &GeometryAnalysis,
    manual_value: Option<f64>,
) -> FcComparison {
    let key = parameter.key.as_str();
    let meta = builtin_param_meta(key);
    let mut comparison = if meta.is_none() {
        build_custom_numeric_comparison(parameter, &template.unit, manual_value)
    } else {
        match key {
            "padShape" | "exposedPadShape" => build_pad_shape_comparison(parameter, group),
            "mechanicalPinShape" => build_mechanical_shape_comparison(parameter, group),
            "locatingHolePosition" | "mechanicalPinPosition" | "pin1MarkerPosition" => {
                build_point_comparison(parameter, group, &template.unit, analysis)
            }
            "placeBoundPresent" | "assemblyBodyPresent" | "silkOutlinePresent"
            | "pin1MarkerPresent" => build_boolean_measurement_comparison(
                parameter,
                group.measurements.iter().find(|item| item.key == key),
            ),
            "pin1MarkerType" => build_marker_enum_comparison(parameter, group, analysis),
            "pin1MarkerLineWidth" | "pin1MarkerSize" | "pin1MarkerPadClearance" => {
                build_marker_numeric_comparison(parameter, group, &template.unit, analysis)
            }
            "model3dPresent" => build_model3d_boolean_comparison(parameter, group),
            "model3dEnvelopeX" | "model3dEnvelopeY" | "model3dEnvelopeZ"
            | "model3dOffsetX" | "model3dOffsetY" | "model3dOffsetZ"
            | "model3dRotation" | "model3dScale" => {
                build_model3d_numeric_comparison(parameter, group, &template.unit)
            }
            "refdesSilkPresent" => {
                build_refdes_presence_comparison(parameter, group, "silkscreen")
            }
            "refdesAssemblyPresent" => {
                build_refdes_presence_comparison(parameter, group, "assembly")
            }
            "refdesTextMatchesRefdes" => build_refdes_matches_comparison(parameter, group),
            "refdesInsidePlaceBound" => build_refdes_inside_comparison(parameter, group, analysis),
            "refdesTextHeight" | "refdesTextLineWidth" | "refdesPadClearance" => {
                build_refdes_numeric_comparison(parameter, group, &template.unit)
            }
            "refdesRotation" => build_refdes_rotation_comparison(parameter, group),
            "refdesPlacement" => build_refdes_placement_comparison(parameter, group, analysis),
            "originConvention" => {
                build_origin_convention_comparison(parameter, group, &template.unit, analysis)
            }
            "originOffsetX" | "originOffsetY" => {
                build_origin_offset_comparison(parameter, group, template, &template.unit, analysis)
            }
            _ if is_role_numeric_key(key) => {
                build_role_numeric_comparison(parameter, group, &template.unit)
            }
            _ => build_builtin_numeric_comparison(parameter, group, &template.unit),
        }
    };
    match meta {
        Some(meta) => {
            comparison.standard_source = meta.source.to_string();
            comparison.category = meta.category.to_string();
        }
        None => {
            let source = parameter.source.trim();
            comparison.standard_source = if source.is_empty() {
                FC_SOURCE_UNSPECIFIED.to_string()
            } else {
                source.to_string()
            };
            comparison.category = FC_CATEGORY_CUSTOM.to_string();
        }
    }
    comparison
}

fn effective_role_overrides(template: &FcTemplate) -> FcPinRoleOverrides {
    let mut overrides = template.pin_role_overrides.clone();
    if overrides.exposed_pin_numbers.is_empty() && !template.exposed_pin_numbers.is_empty() {
        overrides.exposed_pin_numbers = template.exposed_pin_numbers.clone();
    }
    overrides
}

fn parameter_covers_all_role_objects(parameter: &FcParameter) -> bool {
    if builtin_param_meta(&parameter.key).map(|meta| meta.kind) == Some(FC_KIND_POINT) {
        parameter.targets.is_empty()
            || parameter
                .targets
                .iter()
                .any(|target| target.pin_numbers.is_empty())
    } else {
        parameter.pin_numbers.is_empty()
    }
}

fn parameter_role_selectors(parameter: &FcParameter) -> Vec<String> {
    if builtin_param_meta(&parameter.key).map(|meta| meta.kind) == Some(FC_KIND_POINT) {
        parameter
            .targets
            .iter()
            .flat_map(|target| target.pin_numbers.iter().cloned())
            .collect()
    } else {
        parameter.pin_numbers.clone()
    }
}

fn build_group_warnings(
    group: &FcFootprintGroup,
    template: &FcTemplate,
    analysis: &GeometryAnalysis,
) -> Vec<FcWarning> {
    let enabled_params: Vec<&FcParameter> = template
        .parameters
        .iter()
        .filter(|parameter| parameter.enabled)
        .collect();
    let has_category = |category: &str| {
        enabled_params.iter().any(|parameter| {
            builtin_param_meta(&parameter.key)
                .map(|meta| meta.category == category)
                .unwrap_or(false)
        })
    };
    let mut warnings: Vec<FcWarning> = Vec::new();
    let role_pins = |class: &str| -> Vec<String> {
        role_entries(&group.pins, class)
            .into_iter()
            .map(|(index, pin)| pin_display_label(pin, index))
            .collect()
    };
    if !has_category(FC_CATEGORY_EXPOSED) {
        let pins = role_pins(FC_PAD_CLASS_EXPOSED);
        if !pins.is_empty() {
            warnings.push(FcWarning {
                code: "unconfigured_category".to_string(),
                category: FC_CATEGORY_EXPOSED.to_string(),
                pins,
                detail: String::new(),
            });
        }
    }
    for (category, class) in [
        (FC_CATEGORY_LOCATING_HOLE, FC_PAD_CLASS_LOCATING_HOLE),
        (FC_CATEGORY_MECHANICAL_PIN, FC_PAD_CLASS_MECHANICAL),
    ] {
        if !has_category(category) {
            let pins = role_pins(class);
            if !pins.is_empty() {
                warnings.push(FcWarning {
                    code: "unconfigured_category".to_string(),
                    category: category.to_string(),
                    pins,
                    detail: String::new(),
                });
                continue;
            }
        }
        let category_params: Vec<&&FcParameter> = enabled_params
            .iter()
            .filter(|parameter| {
                builtin_param_meta(&parameter.key)
                    .map(|meta| meta.category == category)
                    .unwrap_or(false)
            })
            .collect();
        if category_params.is_empty()
            || category_params
                .iter()
                .any(|parameter| parameter_covers_all_role_objects(parameter))
        {
            continue;
        }
        let entries = role_entries(&group.pins, class);
        let mut covered_indices: HashSet<usize> = HashSet::new();
        let mut selectors: Vec<String> = Vec::new();
        for parameter in &category_params {
            let items = parameter_role_selectors(parameter);
            selectors.extend(items.iter().cloned());
            let set = pin_selector_set(&items);
            for (index, pin) in &entries {
                if pin_matches_selector(&set, pin, *index) {
                    covered_indices.insert(*index);
                }
            }
        }
        let uncovered: Vec<String> = entries
            .iter()
            .filter(|(index, _)| !covered_indices.contains(index))
            .map(|(index, pin)| pin_display_label(pin, *index))
            .collect();
        if !uncovered.is_empty() {
            let keys: Vec<String> = category_params
                .iter()
                .map(|parameter| parameter.key.clone())
                .collect();
            warnings.push(FcWarning {
                code: "uncovered_role_objects".to_string(),
                category: category.to_string(),
                pins: uncovered,
                detail: keys.join(","),
            });
        }
    }
    if !has_category(FC_CATEGORY_BODY)
        && (analysis.place_bound_bbox.is_some() || analysis.assembly_bbox.is_some())
    {
        warnings.push(FcWarning {
            code: "unconfigured_category".to_string(),
            category: FC_CATEGORY_BODY.to_string(),
            pins: Vec::new(),
            detail: String::new(),
        });
    }
    if !has_category(FC_CATEGORY_MODEL3D) && group.model3d.present {
        warnings.push(FcWarning {
            code: "unconfigured_category".to_string(),
            category: FC_CATEGORY_MODEL3D.to_string(),
            pins: Vec::new(),
            detail: String::new(),
        });
    }
    if !has_category(FC_CATEGORY_SILK_OUTLINE) && !analysis.outline_indices.is_empty() {
        warnings.push(FcWarning {
            code: "unconfigured_category".to_string(),
            category: FC_CATEGORY_SILK_OUTLINE.to_string(),
            pins: Vec::new(),
            detail: String::new(),
        });
    }
    if !has_category(FC_CATEGORY_PIN1_MARKER)
        && (analysis.marker_index.is_some() || analysis.marker_ambiguous)
    {
        warnings.push(FcWarning {
            code: "unconfigured_category".to_string(),
            category: FC_CATEGORY_PIN1_MARKER.to_string(),
            pins: Vec::new(),
            detail: String::new(),
        });
    }
    if !has_category(FC_CATEGORY_REFDES)
        && group.instances.iter().any(|instance| {
            instance
                .texts
                .iter()
                .any(|text| refdes_text_family(&text.layer).is_some())
        })
    {
        warnings.push(FcWarning {
            code: "unconfigured_category".to_string(),
            category: FC_CATEGORY_REFDES.to_string(),
            pins: Vec::new(),
            detail: String::new(),
        });
    }
    warnings
}

fn empty_source_summary(source: &str) -> FcSourceSummary {
    FcSourceSummary {
        source: source.to_string(),
        ..FcSourceSummary::default()
    }
}

fn record_source_summary(summary: &mut FcSourceSummary, status: &str) {
    summary.total += 1;
    match status {
        "pass" => summary.pass += 1,
        "fail" => summary.fail += 1,
        "review" => summary.review += 1,
        "unable" => summary.unable += 1,
        _ => summary.not_checked += 1,
    }
}

fn build_source_summaries(groups: &[FcGroupResult]) -> Vec<FcSourceSummary> {
    let mut datasheet = empty_source_summary(FC_SOURCE_DATASHEET);
    let mut design_spec = empty_source_summary(FC_SOURCE_DESIGN_SPEC);
    let mut unspecified = empty_source_summary(FC_SOURCE_UNSPECIFIED);
    for group in groups {
        for comparison in &group.comparisons {
            match comparison.standard_source.as_str() {
                FC_SOURCE_DATASHEET => record_source_summary(&mut datasheet, &comparison.status),
                FC_SOURCE_DESIGN_SPEC => {
                    record_source_summary(&mut design_spec, &comparison.status)
                }
                _ => record_source_summary(&mut unspecified, &comparison.status),
            }
        }
    }
    let mut summaries = vec![datasheet, design_spec];
    if unspecified.total > 0 {
        summaries.push(unspecified);
    }
    summaries
}

fn evaluate_group(
    group: &FcFootprintGroup,
    template: Option<&FcTemplate>,
    manual_values: Option<&HashMap<String, f64>>,
    manual_distances_input: Option<&Vec<FcManualDistance>>,
    overlay_review_input: Option<&FcOverlayReview>,
    override_map: Option<&HashMap<String, FcOverrideInput>>,
) -> CommandResult<FcGroupResult> {
    let bound = template.is_some();
    let template_unit = template
        .map(|item| item.unit.as_str())
        .unwrap_or("mm")
        .to_string();
    if let Some(map) = override_map {
        for (key, entry) in map {
            validate_override_input(entry, key)?;
        }
    }

    let role_overrides = template.map(effective_role_overrides);
    let has_role_overrides = role_overrides.as_ref().is_some_and(|overrides| {
        !overrides.exposed_pin_numbers.is_empty()
            || !overrides.mechanical_pin_numbers.is_empty()
            || !overrides.locating_hole_pin_numbers.is_empty()
    });
    let effective_group = if has_role_overrides {
        role_overrides
            .as_ref()
            .map(|overrides| apply_template_role_overrides(group, overrides))
    } else {
        None
    };
    let base_group = effective_group.as_ref().unwrap_or(group);
    let marker_selector = template
        .map(|item| {
            item.parameters
                .iter()
                .find(|parameter| {
                    parameter.enabled && !parameter.marker_selector.trim().is_empty()
                })
                .map(|parameter| parameter.marker_selector.trim().to_string())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let selector_group = if marker_selector.is_empty() {
        None
    } else {
        let mut copy = base_group.clone();
        recompute_group_measurements_with_selector(&mut copy, &marker_selector);
        Some(copy)
    };
    let group = selector_group.as_ref().unwrap_or(base_group);
    let analysis = analyze_geometry_with_selector(group, &marker_selector);

    let overlay_review = match overlay_review_input {
        Some(raw) => {
            let status = trim_lower(&raw.status);
            if !matches!(status.as_str(), "" | "pass" | "review" | "fail") {
                return Err(fc_error(
                    "FC_EVAL_INPUT_INVALID",
                    "Overlay review status is invalid.",
                    format!("{}: {}", group.footprint_name, raw.status),
                ));
            }
            let note = raw.note.trim().to_string();
            if char_count(&note) > FC_MAX_NOTES_CHARS {
                return Err(fc_error(
                    "FC_EVAL_INPUT_INVALID",
                    "Overlay review note is too long.",
                    group.footprint_name.clone(),
                ));
            }
            if status.is_empty() && note.is_empty() {
                None
            } else {
                Some(FcOverlayReview { status, note })
            }
        }
        None => None,
    };

    let mut manual_distances: Vec<FcManualDistance> = Vec::new();
    if let Some(raw_list) = manual_distances_input {
        if raw_list.len() > 100 {
            return Err(fc_error(
                "FC_EVAL_INPUT_INVALID",
                "Too many manual distance records for a footprint group.",
                format!("{}: {}", group.footprint_name, raw_list.len()),
            ));
        }
        let mut seen_ids: HashSet<String> = HashSet::new();
        for (index, raw) in raw_list.iter().enumerate() {
            let unit = trim_lower(&raw.unit);
            let unit = if unit.is_empty() {
                template_unit.clone()
            } else if unit == "mm" || unit == "mil" {
                unit
            } else {
                return Err(fc_error(
                    "FC_EVAL_INPUT_INVALID",
                    "Manual distance unit must be mm or mil.",
                    format!("{}: {}", group.footprint_name, raw.unit),
                ));
            };
            for value in [raw.measured, raw.expected].into_iter().flatten() {
                if !value.is_finite() || value.abs() > 1.0e12 {
                    return Err(fc_error(
                        "FC_EVAL_INPUT_INVALID",
                        "Manual distance value is invalid.",
                        group.footprint_name.clone(),
                    ));
                }
            }
            let label = raw.label.trim().to_string();
            if char_count(&label) > FC_MAX_LABEL_CHARS {
                return Err(fc_error(
                    "FC_EVAL_INPUT_INVALID",
                    "Manual distance label is too long.",
                    group.footprint_name.clone(),
                ));
            }
            let notes = raw.notes.trim().to_string();
            if char_count(&notes) > FC_MAX_NOTES_CHARS {
                return Err(fc_error(
                    "FC_EVAL_INPUT_INVALID",
                    "Manual distance notes are too long.",
                    group.footprint_name.clone(),
                ));
            }
            let mut id = raw.id.trim().to_string();
            let valid_id = !id.is_empty()
                && id.len() <= 64
                && id
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
            if !valid_id || seen_ids.contains(&id) {
                id = format!("md_{}", Uuid::new_v4().simple());
            }
            seen_ids.insert(id.clone());
            manual_distances.push(FcManualDistance {
                id,
                label: if label.is_empty() {
                    format!("#{}", index + 1)
                } else {
                    label
                },
                measured: raw.measured,
                expected: raw.expected,
                unit,
                notes,
            });
        }
    }

    let mut comparisons: Vec<FcComparison> = Vec::new();
    let mut warnings: Vec<FcWarning> = Vec::new();
    let mut group_standard_refs = FcStandardRefs::default();
    if let Some(template) = template {
        group_standard_refs = template.standard_refs.clone();
        if let Some(expected_pin_count) = template.pin_count_expected {
            let mut comparison = build_pin_count_comparison(group, expected_pin_count);
            comparison.standard_source = FC_SOURCE_DATASHEET.to_string();
            comparison.category = FC_CATEGORY_ELECTRICAL.to_string();
            apply_override_to_comparison(&mut comparison, override_map);
            comparisons.push(comparison);
        }
        if !template.mount_type.trim().is_empty() {
            let mut comparison = build_mount_type_comparison(group, &template.mount_type);
            comparison.standard_source = FC_SOURCE_DATASHEET.to_string();
            comparison.category = "mount".to_string();
            apply_override_to_comparison(&mut comparison, override_map);
            comparisons.push(comparison);
        }
        for parameter in &template.parameters {
            if !parameter.enabled {
                continue;
            }
            let manual_value = manual_values.and_then(|map| map.get(&parameter.key).copied());
            let mut comparison =
                build_parameter_comparison(parameter, group, template, &analysis, manual_value);
            apply_override_to_comparison(&mut comparison, override_map);
            comparisons.push(comparison);
        }
        warnings = build_group_warnings(group, template, &analysis);
    }

    let auto_status = aggregate_status(comparisons.iter().map(|item| item.auto_status.clone()));
    let status = aggregate_status(comparisons.iter().map(|item| item.status.clone()));
    let (spec_id, spec_name, spec_updated_at, spec_unit) = match template {
        Some(item) => (
            item.id.clone(),
            item.name.clone(),
            item.updated_at,
            item.unit.clone(),
        ),
        None => (String::new(), String::new(), 0, "mm".to_string()),
    };
    Ok(FcGroupResult {
        footprint_name: group.footprint_name.clone(),
        symbol_name: group.symbol_name.clone(),
        bound,
        spec_id,
        spec_name,
        spec_updated_at,
        spec_unit,
        standard_refs: group_standard_refs,
        refdes: group.refdes.clone(),
        instance_count: group.instance_count,
        layer_counts: group.layer_counts.clone(),
        layers: group.layers.clone(),
        mount_type: group.mount_type.clone(),
        measured_pin_count: group.pin_count,
        locating_hole_count: group.locating_hole_count,
        symbol_type: group.symbol_type.clone(),
        status,
        auto_status,
        comparisons,
        warnings,
        measurements: group.measurements.clone(),
        pads: group.pins.clone(),
        diagnostics: group.diagnostics.clone(),
        overlay_review,
        manual_distances,
    })
}


// -- CIS library-scope footprint adapter -------------------------------------

pub(crate) struct CisLibraryFootprintEval {
    pub group: FcFootprintGroup,
    pub result: FcGroupResult,
}

const CIS_LIBRARY_INAPPLICABLE_KEYS: &[&str] = &[
    "refdesSilkPresent",
    "refdesAssemblyPresent",
    "refdesTextMatchesRefdes",
    "refdesTextHeight",
    "refdesTextLineWidth",
    "refdesRotation",
    "refdesPlacement",
    "refdesInsidePlaceBound",
    "refdesPadClearance",
];

pub(crate) fn cis_list_templates(app: &AppHandle) -> CommandResult<Vec<FcTemplateSummary>> {
    let dir = template_dir(app)?;
    list_templates_in(&dir)
}

pub(crate) fn cis_get_template(app: &AppHandle, id: &str) -> CommandResult<FcTemplate> {
    let dir = template_dir(app)?;
    get_template_in(&dir, id)
}

fn cis_aggregate_library_status(statuses: impl IntoIterator<Item = String>) -> String {
    let mut best = "pass";
    let mut any = false;
    for status in statuses {
        let normalized = trim_lower(&status);
        if normalized == "not_applicable" {
            continue;
        }
        any = true;
        if status_rank(&normalized) > status_rank(best) {
            best = match normalized.as_str() {
                "fail" => "fail",
                "review" => "review",
                "unable" => "unable",
                "not_checked" => "not_checked",
                "pass" => "pass",
                _ => "not_checked",
            };
        }
    }
    if any {
        best.to_string()
    } else {
        "not_checked".to_string()
    }
}

fn cis_pad_figure(pad: &crate::lcsc::ir::PadIr) -> String {
    use crate::lcsc::ir::PadShape;
    match &pad.shape {
        PadShape::Circle => "CIRCLE".to_string(),
        PadShape::Oblong => {
            if pad.height_mm > pad.width_mm {
                "OBLONG_Y".to_string()
            } else {
                "OBLONG_X".to_string()
            }
        }
        PadShape::Rect => {
            if (pad.width_mm - pad.height_mm).abs() < 0.005 {
                "SQUARE".to_string()
            } else {
                "RECTANGLE".to_string()
            }
        }
        PadShape::Polygon { .. } => "SHAPE".to_string(),
    }
}

fn cis_geometry_line_segment(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    width: f64,
) -> FcGeomSegment {
    FcGeomSegment {
        kind: "line".to_string(),
        x1_mm: x1,
        y1_mm: y1,
        x2_mm: x2,
        y2_mm: y2,
        width_mm: width,
        is_circle: false,
        center_x_mm: None,
        center_y_mm: None,
        radius_mm: None,
    }
}

fn cis_geometry_object_from_ir(index: usize, graphic: &crate::lcsc::ir::FootprintGraphic) -> Option<FcGeometryObject> {
    use crate::lcsc::ir::{FootprintGraphic, FootprintLayer};
    let layer_name = |layer: FootprintLayer| -> Option<&'static str> {
        match layer {
            FootprintLayer::SilkTop => Some("PACKAGE GEOMETRY/SILKSCREEN_TOP"),
            FootprintLayer::AssemblyTop => Some("PACKAGE GEOMETRY/ASSEMBLY_TOP"),
            FootprintLayer::PlaceBoundTop => Some("PACKAGE GEOMETRY/PLACE_BOUND_TOP"),
            _ => None,
        }
    };
    let id = format!("ir_geom_{}", index + 1);
    match graphic {
        FootprintGraphic::Polyline { layer, width_mm, points } => {
            let layer = layer_name(*layer)?;
            if points.len() < 2 {
                return None;
            }
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for point in points {
                min_x = min_x.min(point[0]);
                min_y = min_y.min(point[1]);
                max_x = max_x.max(point[0]);
                max_y = max_y.max(point[1]);
            }
            let half = width_mm.max(0.0) / 2.0;
            let segments: Vec<FcGeomSegment> = points
                .windows(2)
                .map(|pair| {
                    cis_geometry_line_segment(
                        pair[0][0],
                        pair[0][1],
                        pair[1][0],
                        pair[1][1],
                        *width_mm,
                    )
                })
                .collect();
            Some(FcGeometryObject {
                id,
                layer: layer.to_string(),
                side: "TOP".to_string(),
                object_kind: "track".to_string(),
                bbox: FcBBox {
                    min_x_mm: min_x - half,
                    min_y_mm: min_y - half,
                    max_x_mm: max_x + half,
                    max_y_mm: max_y + half,
                },
                segment_count: segments.len(),
                segments,
                truncated: false,
                shape_only: false,
                is_circle: false,
            })
        }
        FootprintGraphic::Circle { layer, cx_mm, cy_mm, radius_mm, width_mm } => {
            let layer = layer_name(*layer)?;
            if *radius_mm <= 0.0001 {
                return None;
            }
            let half = width_mm.max(0.0) / 2.0;
            let extent = radius_mm + half;
            let segment = FcGeomSegment {
                kind: "arc".to_string(),
                x1_mm: cx_mm + radius_mm,
                y1_mm: *cy_mm,
                x2_mm: cx_mm + radius_mm,
                y2_mm: *cy_mm,
                width_mm: width_mm.max(0.0),
                is_circle: true,
                center_x_mm: Some(*cx_mm),
                center_y_mm: Some(*cy_mm),
                radius_mm: Some(*radius_mm),
            };
            Some(FcGeometryObject {
                id,
                layer: layer.to_string(),
                side: "TOP".to_string(),
                object_kind: "circle".to_string(),
                bbox: FcBBox {
                    min_x_mm: cx_mm - extent,
                    min_y_mm: cy_mm - extent,
                    max_x_mm: cx_mm + extent,
                    max_y_mm: cy_mm + extent,
                },
                segments: vec![segment],
                segment_count: 1,
                truncated: false,
                shape_only: false,
                is_circle: true,
            })
        }
        FootprintGraphic::Polygon { layer, points, filled } => {
            let layer = layer_name(*layer)?;
            if points.len() < 3 {
                return None;
            }
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for point in points {
                min_x = min_x.min(point[0]);
                min_y = min_y.min(point[1]);
                max_x = max_x.max(point[0]);
                max_y = max_y.max(point[1]);
            }
            let mut segments = Vec::new();
            for index in 0..points.len() {
                let a = points[index];
                let b = points[(index + 1) % points.len()];
                segments.push(cis_geometry_line_segment(
                    a[0],
                    a[1],
                    b[0],
                    b[1],
                    0.0,
                ));
            }
            Some(FcGeometryObject {
                id,
                layer: layer.to_string(),
                side: "TOP".to_string(),
                object_kind: if *filled { "polygon" } else { "polyline" }.to_string(),
                bbox: FcBBox {
                    min_x_mm: min_x,
                    min_y_mm: min_y,
                    max_x_mm: max_x,
                    max_y_mm: max_y,
                },
                segment_count: segments.len(),
                segments,
                truncated: false,
                shape_only: false,
                is_circle: false,
            })
        }
    }
}

pub(crate) fn cis_build_library_group(
    footprint_name: &str,
    ir: &crate::lcsc::LcscComponentIr,
    model3d_present: bool,
) -> FcFootprintGroup {
    use crate::lcsc::ir::{DrillKind, PadLayer};

    let mut pins: Vec<SkillPin> = Vec::new();
    for pad in &ir.footprint.pads {
        let (hole_type, drill_diameter_mm, drill_width_mm, drill_height_mm, plating) =
            match &pad.drill {
                None => (String::new(), 0.0, 0.0, 0.0, String::new()),
                Some(drill) => {
                    let plated = if drill.plated { "PLATED" } else { "NON_PLATED" };
                    match drill.kind {
                        DrillKind::Circle => (
                            "CIRCLE_DRILL".to_string(),
                            drill.diameter_mm,
                            0.0,
                            0.0,
                            plated.to_string(),
                        ),
                        DrillKind::OvalSlot | DrillKind::RectSlot => {
                            let normalized = ((drill.slot_rotation_deg % 180.0) + 180.0) % 180.0;
                            let vertical = (normalized - 90.0).abs() < 45.0;
                            let (width, height) = if vertical {
                                (drill.diameter_mm, drill.slot_length_mm)
                            } else {
                                (drill.slot_length_mm, drill.diameter_mm)
                            };
                            let hole_type = if matches!(drill.kind, DrillKind::RectSlot) {
                                "RECTANGLE_SLOT"
                            } else {
                                "OVAL_SLOT"
                            };
                            (
                                hole_type.to_string(),
                                drill.diameter_mm,
                                width,
                                height,
                                plated.to_string(),
                            )
                        }
                    }
                }
            };
        let unnumbered = pad.number.trim().is_empty();
        let is_mechanical = unnumbered && !pad.is_thermal_pad;
        let is_through = matches!(pad.layer, PadLayer::Multi) || pad.drill.is_some();
        let pad_valid = pad.width_mm > 0.005 && pad.height_mm > 0.005 && !is_mechanical;
        let padstack = if pad.padstack_name.trim().is_empty() {
            format!("ir_pad_{}", pins.len() + 1)
        } else {
            pad.padstack_name.clone()
        };
        pins.push(SkillPin {
            number: pad.number.trim().to_string(),
            padstack,
            x_mm: pad.x_mm,
            y_mm: pad.y_mm,
            rotation_deg: pad.rotation_deg,
            is_through,
            is_mechanical,
            pad_width_mm: pad.width_mm,
            pad_height_mm: pad.height_mm,
            pad_figure: cis_pad_figure(pad),
            pad_valid,
            hole_type,
            drill_diameter_mm,
            drill_width_mm,
            drill_height_mm,
            plating,
            padstack_usage: if pad.drill.is_some() {
                "PTH".to_string()
            } else {
                "SMD".to_string()
            },
        });
    }
    for hole in &ir.footprint.holes {
        pins.push(SkillPin {
            number: String::new(),
            padstack: if hole.padstack_name.trim().is_empty() {
                "npth_hole".to_string()
            } else {
                hole.padstack_name.clone()
            },
            x_mm: hole.x_mm,
            y_mm: hole.y_mm,
            rotation_deg: 0.0,
            is_through: true,
            is_mechanical: true,
            pad_width_mm: 0.0,
            pad_height_mm: 0.0,
            pad_figure: String::new(),
            pad_valid: false,
            hole_type: "CIRCLE_DRILL".to_string(),
            drill_diameter_mm: hole.diameter_mm,
            drill_width_mm: 0.0,
            drill_height_mm: 0.0,
            plating: "NON_PLATED".to_string(),
            padstack_usage: "MECHANICAL_HOLE".to_string(),
        });
    }

    let package_geometry: Vec<FcGeometryObject> = ir
        .footprint
        .graphics
        .iter()
        .enumerate()
        .filter_map(|(index, graphic)| cis_geometry_object_from_ir(index, graphic))
        .collect();

    let model3d = if model3d_present {
        match &ir.step_model {
            Some(step) => FcModel3d {
                available: true,
                present: true,
                envelope_x_mm: (step.width_mm > 0.0).then_some(step.width_mm),
                envelope_y_mm: (step.height_mm > 0.0).then_some(step.height_mm),
                envelope_z_mm: step.model_height_mm.filter(|value| *value > 0.0),
                offset_x_mm: Some(step.offset_x_mm),
                offset_y_mm: Some(step.offset_y_mm),
                offset_z_mm: Some(step.offset_z_mm),
                rotation_deg: Some(step.rotation_z_deg),
                scale: Some(1.0),
                reason_code: String::new(),
                reason_detail: String::new(),
                source: "lcsc_ir".to_string(),
            },
            None => FcModel3d::default(),
        }
    } else {
        FcModel3d {
            reason_detail: "3D model is not staged for this candidate.".to_string(),
            ..FcModel3d::default()
        }
    };

    let skill_group = SkillGroup {
        footprint_name: if footprint_name.trim().is_empty() {
            ir.footprint_name.clone()
        } else {
            footprint_name.trim().to_string()
        },
        symbol_name: ir.symbol_name.clone(),
        representative_x_mm: 0.0,
        representative_y_mm: 0.0,
        representative_rotation_deg: 0.0,
        representative_mirrored: false,
        instances: Vec::new(),
        pins,
        package_geometry,
        model3d,
    };
    build_group_from_skill(&skill_group)
}

pub(crate) fn cis_evaluate_library_group(
    footprint_name: &str,
    template: Option<&FcTemplate>,
    ir: &crate::lcsc::LcscComponentIr,
    model3d_present: bool,
) -> CommandResult<CisLibraryFootprintEval> {
    let group = cis_build_library_group(footprint_name, ir, model3d_present);
    let mut result = evaluate_group(&group, template, None, None, None, None)?;
    for comparison in &mut result.comparisons {
        let board_scope = if comparison.key == "pinCount" || comparison.key == "mountType" {
            false
        } else {
            comparison.category == FC_CATEGORY_REFDES
                || CIS_LIBRARY_INAPPLICABLE_KEYS.contains(&comparison.key.as_str())
        };
        if board_scope {
            comparison.status = "not_applicable".to_string();
            comparison.auto_status = "not_applicable".to_string();
            comparison.reason_code = "library_scope_not_applicable".to_string();
            comparison.reason_detail = String::new();
        }
    }
    result.warnings.retain(|warning| warning.category != FC_CATEGORY_REFDES);
    result.auto_status = cis_aggregate_library_status(
        result.comparisons.iter().map(|comparison| comparison.auto_status.clone()),
    );
    result.status = cis_aggregate_library_status(
        result.comparisons.iter().map(|comparison| comparison.status.clone()),
    );
    Ok(CisLibraryFootprintEval { group, result })
}

fn evaluate_report_for_snapshot(
    dir: &Path,
    snapshot: &FcBoardSnapshot,
    input: &FcEvaluateInput,
) -> CommandResult<FcEvaluationReport> {
    if input.snapshot_id.trim().is_empty() {
        return Err(fc_error(
            "FC_EVAL_INPUT_INVALID",
            "Board snapshot id is required.",
            String::new(),
        ));
    }
    if input.snapshot_id.trim() != snapshot.snapshot_id {
        return Err(fc_error(
            "FC_SNAPSHOT_MISMATCH",
            "Evaluation input belongs to a different board snapshot.",
            format!(
                "Input snapshot '{}', cached snapshot '{}'.",
                input.snapshot_id, snapshot.snapshot_id
            ),
        ));
    }
    for (group_key, values) in &input.manual_values {
        for (key, value) in values {
            if !value.is_finite() || value.abs() > 1.215_131_273_731_273_6e12 {
                return Err(fc_error(
                    "FC_EVAL_INPUT_INVALID",
                    "Manual parameter value is invalid.",
                    format!("{group_key}: {key}"),
                ));
            }
        }
    }
    for (group_key, overrides) in &input.overrides {
        for (key, entry) in overrides {
            validate_override_input(entry, key).map_err(|mut error| {
                error.detail = format!("{group_key}: {}", error.detail);
                error
            })?;
        }
    }

    let bindings: HashMap<String, String> = input
        .bindings
        .iter()
        .map(|(key, value)| (canonical_key(key), value.trim().to_string()))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    let manual_values_map: HashMap<String, &HashMap<String, f64>> = input
        .manual_values
        .iter()
        .map(|(key, value)| (canonical_key(key), value))
        .collect();
    let manual_distances_map: HashMap<String, &Vec<FcManualDistance>> = input
        .manual_distances
        .iter()
        .map(|(key, value)| (canonical_key(key), value))
        .collect();
    let overlay_review_map: HashMap<String, &FcOverlayReview> = input
        .overlay_reviews
        .iter()
        .map(|(key, value)| (canonical_key(key), value))
        .collect();
    let overrides_map: HashMap<String, &HashMap<String, FcOverrideInput>> = input
        .overrides
        .iter()
        .map(|(key, value)| (canonical_key(key), value))
        .collect();

    let mut templates: HashMap<String, FcTemplate> = HashMap::new();
    let mut groups: Vec<FcGroupResult> = Vec::with_capacity(snapshot.groups.len());
    for group in &snapshot.groups {
        let key = canonical_key(&group.footprint_name);
        let spec_id = bindings.get(&key).map(String::as_str).unwrap_or("");
        let template = if spec_id.is_empty() {
            None
        } else {
            if !templates.contains_key(spec_id) {
                let loaded = get_template_in(dir, spec_id)?;
                templates.insert(spec_id.to_string(), loaded);
            }
            templates.get(spec_id)
        };
        let result = evaluate_group(
            group,
            template,
            manual_values_map.get(&key).copied(),
            manual_distances_map.get(&key).copied(),
            overlay_review_map.get(&key).copied(),
            overrides_map.get(&key).copied(),
        )?;
        groups.push(result);
    }

    let mut status_counts = FcStatusCounts::default();
    let mut bound_group_count = 0usize;
    for group in &groups {
        status_counts.record(&group.status);
        if group.bound {
            bound_group_count += 1;
        }
    }
    let total_groups = groups.len();
    let unbound_group_count = total_groups.saturating_sub(bound_group_count);
    let source_summaries = build_source_summaries(&groups);
    let now = now_ms();
    Ok(FcEvaluationReport {
        schema_version: FC_TEMPLATE_SCHEMA_VERSION,
        evaluated_at: now,
        snapshot_id: snapshot.snapshot_id.clone(),
        captured_at: snapshot.captured_at,
        app_version: snapshot.app_version.clone(),
        design_name: snapshot.design_name.clone(),
        design_path: snapshot.design_path.clone(),
        units: snapshot.units.clone(),
        accuracy: snapshot.accuracy,
        read_only: snapshot.read_only,
        design_modified: snapshot.design_modified,
        allegro_version: snapshot.allegro_version.clone(),
        component_count: snapshot.component_count,
        unique_group_count: total_groups,
        bound_group_count,
        unbound_group_count,
        status_counts,
        source_summaries,
        groups,
    })
}

// -- Report rendering and export --------------------------------------------

fn is_zh_locale(locale: &str) -> bool {
    locale.trim().to_ascii_lowercase().starts_with("zh")
}

fn localize_status(status: &str, zh: bool) -> String {
    match (status, zh) {
        ("pass", true) => "通过".to_string(),
        ("fail", true) => "不通过".to_string(),
        ("review", true) => "需复核".to_string(),
        ("unable", true) => "无法测量".to_string(),
        ("not_checked", true) => "未检查".to_string(),
        ("pass", false) => "Pass".to_string(),
        ("fail", false) => "Fail".to_string(),
        ("review", false) => "Review".to_string(),
        ("unable", false) => "Unable".to_string(),
        ("not_checked", false) => "Not checked".to_string(),
        (_, true) => status.to_string(),
        (_, false) => status.to_string(),
    }
}

fn localize_overlay_status(status: &str, zh: bool) -> String {
    match (status, zh) {
        ("", true) => "未记录".to_string(),
        ("", false) => "Not recorded".to_string(),
        ("pass", true) => "通过".to_string(),
        ("review", true) => "需复核".to_string(),
        ("fail", true) => "不通过".to_string(),
        ("pass", false) => "Pass".to_string(),
        ("review", false) => "Needs review".to_string(),
        ("fail", false) => "Fail".to_string(),
        (_, _) => status.to_string(),
    }
}

fn localize_builtin_key(key: &str, zh: bool) -> String {
    let pair = match key {
        "pinCount" => ("引脚数", "Pin count"),
        "mountType" => ("安装类型", "Mount type"),
        "padWidth" => ("外围焊盘宽度", "Peripheral pad width"),
        "padHeight" => ("外围焊盘高度", "Peripheral pad height"),
        "exposedPadWidth" => ("外露焊盘宽度", "Exposed pad width"),
        "exposedPadHeight" => ("外露焊盘高度", "Exposed pad height"),
        "pitch" => ("引脚间距", "Pitch"),
        "rowSpan" => ("行跨距", "Row span"),
        "colSpan" => ("列跨距", "Column span"),
        "overallSpanX" => ("X 总跨距", "Overall span X"),
        "overallSpanY" => ("Y 总跨距", "Overall span Y"),
        "padShape" => ("外围焊盘形状", "Peripheral pad shape"),
        "exposedPadShape" => ("外露焊盘形状", "Exposed pad shape"),
        "holeDiameter" => ("孔径", "Hole diameter"),
        "slotLength" => ("槽孔长度", "Slot length"),
        "slotWidth" => ("槽孔宽度", "Slot width"),
        "padEdgeGap" => ("相邻焊盘边缘净距", "Pad edge gap"),
        "exposedPadGap" => ("外露焊盘净距", "Exposed pad gap"),
        "locatingHoleCount" => ("定位孔数量", "Locating hole count"),
        "locatingHoleDiameter" => ("定位孔直径", "Locating hole diameter"),
        "locatingHoleSlotLength" => ("定位孔槽长", "Locating hole slot length"),
        "locatingHoleSlotWidth" => ("定位孔槽宽", "Locating hole slot width"),
        "locatingHolePosition" => ("定位孔位置", "Locating hole position"),
        "mechanicalPinCount" => ("机械引脚数量", "Mechanical pin count"),
        "mechanicalPinWidth" => ("机械引脚宽度", "Mechanical pin width"),
        "mechanicalPinHeight" => ("机械引脚高度", "Mechanical pin height"),
        "mechanicalPinDiameter" => ("机械引脚直径", "Mechanical pin diameter"),
        "mechanicalPinShape" => ("机械引脚形状", "Mechanical pin shape"),
        "mechanicalPinPosition" => ("机械引脚位置", "Mechanical pin position"),
        "placeBoundPresent" => ("Place Bound 是否存在", "Place Bound present"),
        "placeBoundWidth" => ("Place Bound 宽度", "Place Bound width"),
        "placeBoundHeight" => ("Place Bound 高度", "Place Bound height"),
        "assemblyBodyPresent" => ("Assembly 本体是否存在", "Assembly body present"),
        "assemblyBodyWidth" => ("Assembly 本体宽度", "Assembly body width"),
        "assemblyBodyHeight" => ("Assembly 本体高度", "Assembly body height"),
        "model3dPresent" => ("3D 模型是否存在", "3D model present"),
        "model3dEnvelopeX" => ("3D 模型 X 包络", "3D model envelope X"),
        "model3dEnvelopeY" => ("3D 模型 Y 包络", "3D model envelope Y"),
        "model3dEnvelopeZ" => ("3D 模型 Z 包络", "3D model envelope Z"),
        "model3dOffsetX" => ("3D 模型 X 偏移", "3D model offset X"),
        "model3dOffsetY" => ("3D 模型 Y 偏移", "3D model offset Y"),
        "model3dOffsetZ" => ("3D 模型 Z 偏移", "3D model offset Z"),
        "model3dRotation" => ("3D 模型旋转角", "3D model rotation"),
        "model3dScale" => ("3D 模型比例", "3D model scale"),
        "silkOutlinePresent" => ("丝印外框是否存在", "Silkscreen outline present"),
        "silkOutlineLineWidth" => ("丝印外框线宽", "Silkscreen outline line width"),
        "silkOutlineWidth" => ("丝印外框宽度", "Silkscreen outline width"),
        "silkOutlineHeight" => ("丝印外框高度", "Silkscreen outline height"),
        "silkOutlineBodyOffset" => ("丝印外框相对本体偏移", "Silkscreen outline body offset"),
        "silkOutlinePadClearance" => ("丝印外框焊盘净距", "Silkscreen outline pad clearance"),
        "pin1MarkerPresent" => ("一脚标识是否存在", "Pin 1 marker present"),
        "pin1MarkerType" => ("一脚标识类型", "Pin 1 marker type"),
        "pin1MarkerLineWidth" => ("一脚标识线宽", "Pin 1 marker line width"),
        "pin1MarkerSize" => ("一脚标识尺寸", "Pin 1 marker size"),
        "pin1MarkerPosition" => ("一脚标识位置", "Pin 1 marker position"),
        "pin1MarkerPadClearance" => ("一脚标识焊盘净距", "Pin 1 marker pad clearance"),
        "refdesSilkPresent" => ("丝印层位号字符是否存在", "Silkscreen refdes present"),
        "refdesAssemblyPresent" => ("装配层位号字符是否存在", "Assembly refdes present"),
        "refdesTextMatchesRefdes" => ("位号字符内容/层匹配", "Refdes text matches"),
        "refdesTextHeight" => ("位号字符高度", "Refdes text height"),
        "refdesTextLineWidth" => ("位号字符线宽", "Refdes text line width"),
        "refdesRotation" => ("位号字符旋转角", "Refdes rotation"),
        "refdesPlacement" => ("位号字符位置", "Refdes placement"),
        "refdesInsidePlaceBound" => ("位号字符位于 Place Bound 内", "Refdes inside Place Bound"),
        "refdesPadClearance" => ("位号字符焊盘净距", "Refdes pad clearance"),
        "originConvention" => ("Origin 约定", "Origin convention"),
        "originOffsetX" => ("Origin X 偏移", "Origin offset X"),
        "originOffsetY" => ("Origin Y 偏移", "Origin offset Y"),
        _ => return key.to_string(),
    };
    if zh { pair.0.to_string() } else { pair.1.to_string() }
}

fn localize_standard_source(source: &str, zh: bool) -> String {
    match source {
        FC_SOURCE_DATASHEET => if zh { "规格书" } else { "Datasheet" }.to_string(),
        FC_SOURCE_DESIGN_SPEC => {
            if zh { "封装设计规范" } else { "Footprint design specification" }.to_string()
        }
        _ => if zh { "未指定" } else { "Unspecified" }.to_string(),
    }
}

fn localize_datum(datum: &str, zh: bool) -> String {
    let trimmed = datum.trim();
    if let Some(pin) = trimmed.strip_prefix("pin:") {
        return if zh {
            format!("Pin {pin}")
        } else {
            format!("Pin {pin}")
        };
    }
    match (trimmed, zh) {
        ("origin", true) => "符号原点".to_string(),
        ("origin", false) => "Symbol origin".to_string(),
        ("body_center", true) => "本体中心".to_string(),
        ("body_center", false) => "Body center".to_string(),
        ("place_bound_center", true) => "Place Bound 中心".to_string(),
        ("place_bound_center", false) => "Place bound center".to_string(),
        ("assembly_center", true) => "Assembly 中心".to_string(),
        ("assembly_center", false) => "Assembly center".to_string(),
        ("pin1", true) => "Pin 1".to_string(),
        ("pin1", false) => "Pin 1".to_string(),
        ("pad_array_center", true) => "焊盘阵列中心".to_string(),
        ("pad_array_center", false) => "Pad array center".to_string(),
        (_, true) | (_, false) => trimmed.to_string(),
    }
}

fn localize_symbol_type(value: &str, zh: bool) -> String {
    match (value, zh) {
        ("package", true) => "封装".to_string(),
        ("package", false) => "Package".to_string(),
        ("mechanical", true) => "机械符号".to_string(),
        ("mechanical", false) => "Mechanical".to_string(),
        ("no_pin", true) => "无引脚符号".to_string(),
        ("no_pin", false) => "No-pin".to_string(),
        (_, _) => value.to_string(),
    }
}

fn localize_reason(code: &str, detail: &str, zh: bool) -> String {
    let detail = detail.trim();
    match (code, zh) {
        ("", true) | ("", false) => String::new(),
        ("not_configured", true) => "未填写期望值".to_string(),
        ("not_configured", false) => "No expected value configured".to_string(),
        ("out_of_tolerance", true) => "超出允许范围".to_string(),
        ("out_of_tolerance", false) => "Out of tolerance".to_string(),
        ("boundary_value", true) => "边界值，需人工确认".to_string(),
        ("boundary_value", false) => "Boundary value; manual confirmation required".to_string(),
        ("measurement_uncertain", true) => "测量结果不确定".to_string(),
        ("measurement_uncertain", false) => "Measurement result is uncertain".to_string(),
        ("partial_invalid_pads", true) => format!("部分焊盘几何不可用（{detail}）"),
        ("partial_invalid_pads", false) => format!("Some pad geometries are unavailable ({detail})"),
        ("duplicate_pin_numbers", true) => format!("重复引脚编号：{detail}"),
        ("duplicate_pin_numbers", false) => format!("Duplicate pin numbers: {detail}"),
        ("unnamed_pin_numbers", true) => format!("存在未命名电气引脚编号（{detail}）"),
        ("unnamed_pin_numbers", false) => format!("Unnamed electrical pin numbers found ({detail})"),
        ("no_electrical_pins", true) => "无电气引脚".to_string(),
        ("no_electrical_pins", false) => "No electrical pins".to_string(),
        ("no_exposed_pads", true) => "未检测到外露焊盘".to_string(),
        ("no_exposed_pads", false) => "No exposed pad detected".to_string(),
        ("no_peripheral_pads", true) => "未检测到外围电气焊盘".to_string(),
        ("no_peripheral_pads", false) => "No peripheral electrical pads found".to_string(),
        ("no_valid_pads", true) => "无有效焊盘几何".to_string(),
        ("no_valid_pads", false) => "No valid pad geometry".to_string(),
        ("no_adjacent_pins", true) => "无同行或同列相邻引脚".to_string(),
        ("no_adjacent_pins", false) => "No adjacent pins found in the same row or column".to_string(),
        ("no_through_holes", true) => "无通孔引脚".to_string(),
        ("no_through_holes", false) => "No through-hole pins".to_string(),
        ("no_hole_data", true) => "无法解析钻孔直径".to_string(),
        ("no_hole_data", false) => "Hole diameter could not be resolved".to_string(),
        ("partial_missing_holes", true) => format!("部分通孔缺少钻孔直径数据（{detail}）"),
        ("partial_missing_holes", false) => {
            format!("Some through-hole pins have no drill diameter data ({detail})")
        }
        ("custom_pad_shape", true) => format!("自定义焊盘形状需人工确认（{detail}）"),
        ("custom_pad_shape", false) => {
            format!("Custom pad shape requires manual confirmation ({detail})")
        }
        ("unknown_pad_shape", true) => format!("无法判定焊盘形状（{detail}）"),
        ("unknown_pad_shape", false) => format!("Pad shape could not be classified ({detail})"),
        ("no_pins", true) => "无引脚".to_string(),
        ("no_pins", false) => "No pins".to_string(),
        ("non_package_symbol", true) => format!("非封装符号（{detail}）"),
        ("non_package_symbol", false) => format!("Non-package symbol ({detail})"),
        ("count_mismatch", true) => "引脚数不一致".to_string(),
        ("count_mismatch", false) => "Pin count mismatch".to_string(),
        ("mount_mismatch", true) => "安装类型不一致".to_string(),
        ("mount_mismatch", false) => "Mount type mismatch".to_string(),
        ("shape_mismatch", true) => "焊盘形状不一致".to_string(),
        ("shape_mismatch", false) => "Pad shape mismatch".to_string(),
        ("missing_manual_value", true) => "缺少人工填写值".to_string(),
        ("missing_manual_value", false) => "Manual value is missing".to_string(),
        ("no_measurement", true) => "无测量结果".to_string(),
        ("no_measurement", false) => "No measurement available".to_string(),
        ("slot_hole", true) => format!("槽孔：{detail}"),
        ("slot_hole", false) => format!("Slot hole: {detail}"),
        ("missing_geometry", true) => "缺少必需几何对象".to_string(),
        ("missing_geometry", false) => "Required geometry is missing".to_string(),
        ("unexpected_geometry", true) => "存在未预期的几何对象".to_string(),
        ("unexpected_geometry", false) => "Unexpected geometry found".to_string(),
        ("ambiguous_geometry", true) => "几何对象存在歧义".to_string(),
        ("ambiguous_geometry", false) => "Geometry is ambiguous".to_string(),
        ("ambiguous_silkscreen_marker", true) => "一脚标识丝印候选不唯一".to_string(),
        ("ambiguous_silkscreen_marker", false) => "Pin 1 silkscreen marker candidates are ambiguous".to_string(),
        ("ambiguous_pin_role", true) => "引脚角色分类存在歧义".to_string(),
        ("ambiguous_pin_role", false) => "Pin role classification is ambiguous".to_string(),
        ("datum_unavailable", true) => "位置基准不可用".to_string(),
        ("datum_unavailable", false) => "Position datum is unavailable".to_string(),
        ("model3d_unavailable", true) => "3D 模型数据不可用".to_string(),
        ("model3d_unavailable", false) => "3D model data is unavailable".to_string(),
        ("model3d_unparseable", true) => "3D 模型数据无法解析".to_string(),
        ("model3d_unparseable", false) => "3D model data could not be parsed".to_string(),
        ("unexpected_model3d", true) => "存在未预期的 3D 模型".to_string(),
        ("unexpected_model3d", false) => "Unexpected 3D model found".to_string(),
        ("missing_refdes", true) => "缺少位号字符".to_string(),
        ("missing_refdes", false) => "Refdes text is missing".to_string(),
        ("unexpected_refdes", true) => "存在未预期的位号字符".to_string(),
        ("unexpected_refdes", false) => "Unexpected refdes text found".to_string(),
        ("multiple_refdes_failures", true) => format!("多个位号字符未通过（{detail}）"),
        ("multiple_refdes_failures", false) => format!("Multiple refdes instances failed ({detail})"),
        ("refdes_text_mismatch", true) => format!("位号字符内容不一致（{detail}）"),
        ("refdes_text_mismatch", false) => format!("Refdes text mismatch ({detail})"),
        ("refdes_layer_mismatch", true) => format!("位号字符所在层与器件面不一致（{detail}）"),
        ("refdes_layer_mismatch", false) => format!("Refdes text layer does not match the instance side ({detail})"),
        ("refdes_outside_place_bound", true) => "位号字符超出 Place Bound".to_string(),
        ("refdes_outside_place_bound", false) => "Refdes text is outside Place Bound".to_string(),
        ("refdes_placement_mismatch", true) => "位号字符位置不符合规则".to_string(),
        ("refdes_placement_mismatch", false) => "Refdes placement does not match the rule".to_string(),
        ("refdes_rotation_mismatch", true) => "位号字符旋转角不符合规则".to_string(),
        ("refdes_rotation_mismatch", false) => "Refdes rotation does not match the allowed values".to_string(),
        ("target_pin_not_found", true) => "位置规则目标对象未找到".to_string(),
        ("target_pin_not_found", false) => "Target object for position rule was not found".to_string(),
        ("position_out_of_tolerance", true) => "位置超出允许公差".to_string(),
        ("position_out_of_tolerance", false) => "Position is out of tolerance".to_string(),
        ("origin_convention_mismatch", true) => "Origin 与约定锚点不重合".to_string(),
        ("origin_convention_mismatch", false) => "Origin does not match the configured anchor".to_string(),
        ("pin1_marker_type_mismatch", true) => "一脚标识类型不符合规则".to_string(),
        ("pin1_marker_type_mismatch", false) => "Pin 1 marker type does not match the rule".to_string(),
        ("pin1_unavailable", true) => "无法确定 Pin 1 位置".to_string(),
        ("pin1_unavailable", false) => "Pin 1 position is unavailable".to_string(),
        ("no_pin1_marker", true) => "未检测到一脚标识".to_string(),
        ("no_pin1_marker", false) => "No Pin 1 marker detected".to_string(),
        ("no_locating_holes", true) => "未检测到定位孔".to_string(),
        ("no_locating_holes", false) => "No locating holes detected".to_string(),
        ("no_locating_hole_diameter", true) => "定位孔无可用直径数据".to_string(),
        ("no_locating_hole_diameter", false) => "No usable locating hole diameter data".to_string(),
        ("no_locating_hole_slots", true) => "定位孔无可用槽孔尺寸".to_string(),
        ("no_locating_hole_slots", false) => "No usable locating hole slot dimensions".to_string(),
        ("no_mechanical_pins", true) => "未检测到机械引脚".to_string(),
        ("no_mechanical_pins", false) => "No mechanical pins detected".to_string(),
        ("no_mechanical_pin_diameter", true) => "机械引脚无可用直径数据".to_string(),
        ("no_mechanical_pin_diameter", false) => "No usable mechanical pin diameter data".to_string(),
        ("no_instances", true) => "无位号实例".to_string(),
        ("no_instances", false) => "No placed instances".to_string(),
        ("no_refdes_text", true) => "未检测到位号字符".to_string(),
        ("no_refdes_text", false) => "No refdes text detected".to_string(),
        ("selector_unmatched", true) => format!("一脚标识选择器未匹配到图形（{detail}）"),
        ("selector_unmatched", false) => format!("Pin 1 marker selector matched no geometry ({detail})"),
        ("no_line_width", true) => "无法解析线宽".to_string(),
        ("no_line_width", false) => "Line width could not be resolved".to_string(),
        ("no_silkscreen_outline", true) => "未检测到丝印外框".to_string(),
        ("no_silkscreen_outline", false) => "No silkscreen outline detected".to_string(),
        ("geometry_truncated", true) => "几何数据被截断".to_string(),
        ("geometry_truncated", false) => "Geometry data was truncated".to_string(),
        ("arc_or_truncated", true) => "含圆弧或截断几何，净距需复核".to_string(),
        ("arc_or_truncated", false) => "Arc or truncated geometry makes clearance uncertain".to_string(),
        ("partial_line_width", true) => "部分图元缺少线宽".to_string(),
        ("partial_line_width", false) => "Some primitives have no line width".to_string(),
        (_, true) | (_, false) => {
            if detail.is_empty() {
                code.to_string()
            } else {
                format!("{code}: {detail}")
            }
        }
    }
}

fn localize_warning(warning: &FcWarning, zh: bool) -> String {
    let category = localize_category(&warning.category, zh);
    let pins = warning.pins.join(", ");
    match warning.code.as_str() {
        "unconfigured_category" => match warning.category.as_str() {
            FC_CATEGORY_EXPOSED => if zh {
                format!("检测到外露焊盘引脚 {pins}，当前规格未配置外露焊盘检查参数。")
            } else {
                format!("Exposed pad pin(s) detected ({pins}), but this spec has no exposed-pad check configured.")
            },
            FC_CATEGORY_LOCATING_HOLE => if zh {
                format!("检测到定位孔（{pins}）但未配置定位孔检查规则。")
            } else {
                format!("Locating hole(s) detected ({pins}) but no locating-hole checks are configured.")
            },
            FC_CATEGORY_MECHANICAL_PIN => if zh {
                format!("检测到机械引脚（{pins}）但未配置机械引脚检查规则。")
            } else {
                format!("Mechanical pin(s) detected ({pins}) but no mechanical-pin checks are configured.")
            },
            _ => if zh {
                format!("检测到{category}但当前规格未配置该类检查规则。")
            } else {
                format!("{category} detected but no checks are configured for this category.")
            },
        },
        "uncovered_role_objects" => if zh {
            format!(
                "{category}对象（{pins}）未被已配置的位置/规则覆盖。"
            )
        } else {
            format!("{category} object(s) ({pins}) are not covered by the configured rules.")
        },
        _ => {
            if warning.detail.trim().is_empty() {
                warning.code.clone()
            } else {
                format!("{}: {}", warning.code, warning.detail)
            }
        }
    }
}

fn localize_category(category: &str, zh: bool) -> String {
    let pair = match category {
        FC_CATEGORY_ELECTRICAL => ("电气焊盘", "electrical pads"),
        FC_CATEGORY_EXPOSED => ("外露焊盘", "exposed pad"),
        FC_CATEGORY_LOCATING_HOLE => ("定位孔", "locating hole"),
        FC_CATEGORY_MECHANICAL_PIN => ("机械引脚", "mechanical pin"),
        FC_CATEGORY_BODY => ("本体几何", "body geometry"),
        FC_CATEGORY_MODEL3D => ("3D 模型", "3D model"),
        FC_CATEGORY_SILK_OUTLINE => ("封装外框丝印", "silkscreen outline"),
        FC_CATEGORY_PIN1_MARKER => ("一脚标识丝印", "Pin 1 marker"),
        FC_CATEGORY_REFDES => ("位号字符", "refdes text"),
        FC_CATEGORY_ORIGIN => ("Origin 坐标", "origin"),
        FC_CATEGORY_CUSTOM => ("自定义", "custom"),
        "mount" => ("安装类型", "mount type"),
        _ => return category.to_string(),
    };
    if zh { pair.0.to_string() } else { pair.1.to_string() }
}

fn format_standard_ref_markdown(reference: &FcStandardRef) -> String {
    let mut parts: Vec<String> = Vec::new();
    for value in [
        reference.document.as_str(),
        reference.revision.as_str(),
        reference.version.as_str(),
        reference.section.as_str(),
        reference.page.as_str(),
        reference.date.as_str(),
        reference.notes.as_str(),
    ] {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_string());
        }
    }
    parts.join(" / ")
}

fn md_escape(value: &str) -> String {
    value
        .replace('|', "\\|")
        .replace(['\r', '\n'], " ")
        .trim()
        .to_string()
}

fn md_cell(value: &str) -> String {
    let escaped = md_escape(value);
    if escaped.is_empty() {
        "—".to_string()
    } else {
        escaped
    }
}

fn format_free_number(value: f64) -> String {
    let raw = format!("{value:.4}");
    let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_delta_markdown(comparison: &FcComparison) -> String {
    let Some(delta) = comparison.delta else {
        return "—".to_string();
    };
    if comparison.kind == "integer" {
        let value = delta.round() as i64;
        if value == 0 {
            "0".to_string()
        } else if value > 0 {
            format!("+{value}")
        } else {
            value.to_string()
        }
    } else {
        let precision = unit_precision(&comparison.unit);
        if delta.abs() < precision * 1.0e-6 {
            format_precision(0.0, precision)
        } else if delta > 0.0 {
            format!("+{}", format_precision(delta, precision))
        } else {
            format_precision(delta, precision)
        }
    }
}

fn comparison_measured_markdown(comparison: &FcComparison, zh: bool) -> String {
    if comparison.kind == "enum" {
        return md_cell(&comparison.measured_text);
    }
    if comparison.measured_display.is_empty() {
        return "—".to_string();
    }
    let precision = unit_precision(&comparison.unit);
    let mut text = comparison.measured_display.clone();
    if let (Some(min_value), Some(max_value), Some(median)) = (
        comparison.measured_min,
        comparison.measured_max,
        comparison.measured_median,
    ) {
        if (max_value - min_value).abs() >= precision * 0.25 {
            text.push_str(&format!(
                " ({} {})",
                if zh { "中位" } else { "median" },
                format_precision(median, precision)
            ));
        }
    }
    if comparison.key == "pitch" {
        if let (Some(dominant), Some(min_value), Some(max_value)) = (
            comparison.measured_dominant,
            comparison.measured_min,
            comparison.measured_max,
        ) {
            if (max_value - min_value).abs() >= precision * 0.25 {
                text.push_str(&format!(
                    ", {} {}",
                    if zh { "主导" } else { "dominant" },
                    format_precision(dominant, precision)
                ));
            }
        }
    }
    if !comparison.worst_label.trim().is_empty() {
        text.push_str(&format!(" @ {}", comparison.worst_label.trim()));
    }
    md_escape(&text)
}

fn comparison_notes_markdown(comparison: &FcComparison, zh: bool) -> String {
    let mut notes: Vec<String> = Vec::new();
    if !comparison.reason_code.is_empty() {
        let mut reason = localize_reason(&comparison.reason_code, &comparison.reason_detail, zh);
        if comparison.reason_code == "out_of_tolerance" {
            if let Some(over) = comparison.over_limit {
                if over > 0.0 {
                    let precision = unit_precision(&comparison.unit);
                    let amount = format_precision(over, precision);
                    reason = if zh {
                        format!("{reason}（超差 {amount} {}）", comparison.unit)
                    } else {
                        format!("{reason} (over by {amount} {})", comparison.unit)
                    };
                }
            }
        }
        if !reason.trim().is_empty() {
            notes.push(reason);
        }
    }
    if let Some(overridden) = &comparison.overridden {
        let auto = localize_status(&comparison.auto_status, zh);
        let manual = localize_status(&overridden.status, zh);
        notes.push(if zh {
            format!(
                "自动判定：{auto}；人工覆盖：{manual}；原因：{}",
                overridden.reason
            )
        } else {
            format!(
                "Auto: {auto}; Override: {manual}; Reason: {}",
                overridden.reason
            )
        });
    }
    md_cell(&notes.join("; "))
}

fn report_comparison_label(comparison: &FcComparison, zh: bool) -> String {
    let is_builtin = comparison.key == "pinCount"
        || comparison.key == "mountType"
        || FC_BUILTIN_PARAM_KEYS.contains(&comparison.key.as_str());
    if is_builtin {
        let label = comparison.label.trim();
        let default_label = localize_builtin_key(&comparison.key, false);
        let legacy_default = match comparison.key.as_str() {
            "padWidth" => "Pad width",
            "padHeight" => "Pad height",
            "padShape" => "Pad shape",
            _ => "",
        };
        if label.is_empty()
            || label == comparison.key
            || label.eq_ignore_ascii_case(&default_label)
            || (!legacy_default.is_empty() && label.eq_ignore_ascii_case(legacy_default))
        {
            return localize_builtin_key(&comparison.key, zh);
        }
    }
    if comparison.label.trim().is_empty() {
        comparison.key.clone()
    } else {
        comparison.label.trim().to_string()
    }
}

fn render_timestamp_utc(ms: u64) -> String {
    let total_seconds = (ms / 1000) as i64;
    let days = total_seconds.div_euclid(86_400);
    let minute_of_day = total_seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    let hour = minute_of_day / 3_600;
    let minute = (minute_of_day % 3_600) / 60;
    let second = minute_of_day % 60;
    format!(
        "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC"
    )
}

fn render_markdown_report(report: &FcEvaluationReport, locale: &str) -> String {
    let zh = is_zh_locale(locale);
    let t = |zh_text: &str, en_text: &str| -> String {
        if zh {
            zh_text.to_string()
        } else {
            en_text.to_string()
        }
    };
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "# {}",
        t("封装检查报告", "Footprint Check Report")
    ));
    lines.push(String::new());

    lines.push(format!(
        "- {}: {}",
        t("设计名称", "Design"),
        md_cell(&report.design_name)
    ));
    if !report.design_path.trim().is_empty() {
        lines.push(format!(
            "- {}: {}",
            t("设计路径", "Design path"),
            md_cell(&report.design_path)
        ));
    }
    lines.push(format!(
        "- {}: {} / {} {}",
        t("设计单位", "Units"),
        md_cell(&report.units),
        t("精度", "accuracy"),
        report.accuracy
    ));
    lines.push(format!(
        "- {}: {} {}; {} {}",
        t("板状态", "Board state"),
        t("已修改", "Modified"),
        if report.design_modified {
            t("是", "Yes")
        } else {
            t("否", "No")
        },
        t("只读", "Read-only"),
        if report.read_only {
            t("是", "Yes")
        } else {
            t("否", "No")
        }
    ));
    lines.push(format!(
        "- {}: {}",
        t("板快照读取时间", "Board snapshot captured"),
        render_timestamp_utc(report.captured_at)
    ));
    lines.push(format!(
        "- {}: {}",
        t("检查时间", "Evaluated"),
        render_timestamp_utc(report.evaluated_at)
    ));
    lines.push(format!(
        "- {}: BoomFlow {} / Allegro {}",
        t("软件版本", "Software"),
        md_cell(&report.app_version),
        md_cell(&report.allegro_version)
    ));
    lines.push(format!(
        "- {}: {} {} / {} {} / {} {} / {} {}",
        t("整板统计", "Board summary"),
        report.component_count,
        t("个已放置器件", "placed components"),
        report.unique_group_count,
        t("个封装组", "footprint groups"),
        report.bound_group_count,
        t("个已绑定规格", "bound specs"),
        report.unbound_group_count,
        t("个未绑定", "unbound")
    ));
    lines.push(String::new());

    lines.push(format!("## {}", t("状态统计", "Status summary")));
    lines.push(String::new());
    lines.push(format!(
        "| {} | {} |",
        t("状态", "Status"),
        t("数量", "Count")
    ));
    lines.push("| :--- | ---: |".to_string());
    for (status, count) in [
        ("fail", report.status_counts.fail),
        ("review", report.status_counts.review),
        ("unable", report.status_counts.unable),
        ("not_checked", report.status_counts.not_checked),
        ("pass", report.status_counts.pass),
    ] {
        lines.push(format!(
            "| {} | {} |",
            localize_status(status, zh),
            count
        ));
    }
    lines.push(String::new());

    if !report.source_summaries.is_empty() {
        lines.push(format!("## {}", t("按标准来源统计", "Summary by standard source")));
        lines.push(String::new());
        lines.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} |",
            t("标准来源", "Source"),
            t("总数", "Total"),
            localize_status("pass", zh),
            localize_status("fail", zh),
            localize_status("review", zh),
            localize_status("unable", zh),
            localize_status("not_checked", zh)
        ));
        lines.push("| :--- | ---: | ---: | ---: | ---: | ---: | ---: |".to_string());
        for summary in &report.source_summaries {
            lines.push(format!(
                "| {} | {} | {} | {} | {} | {} | {} |",
                localize_standard_source(&summary.source, zh),
                summary.total,
                summary.pass,
                summary.fail,
                summary.review,
                summary.unable,
                summary.not_checked
            ));
        }
        lines.push(String::new());
    }

    let mut ordered: Vec<&FcGroupResult> = report.groups.iter().collect();
    ordered.sort_by(|a, b| {
        status_rank(&b.status)
            .cmp(&status_rank(&a.status))
            .then_with(|| {
                a.footprint_name
                    .to_lowercase()
                    .cmp(&b.footprint_name.to_lowercase())
            })
            .then_with(|| a.footprint_name.cmp(&b.footprint_name))
    });

    lines.push(format!("## {}", t("封装汇总", "Footprint groups")));
    lines.push(String::new());
    lines.push(format!(
        "| {} | {} | {} | {} | {} | {} | {} | {} |",
        t("封装名", "Footprint"),
        t("规格模板", "Spec template"),
        t("状态", "Status"),
        t("安装类型", "Mount"),
        t("引脚数", "Pins"),
        t("实例数", "Instances"),
        t("告警", "Warnings"),
        t("叠图结论", "Overlay review")
    ));
    lines.push("| :--- | :--- | :--- | :--- | ---: | ---: | ---: | :--- |".to_string());
    for group in &ordered {
        let spec = if group.bound {
            group.spec_name.clone()
        } else {
            t("未绑定规格", "Unbound")
        };
        let overlay = group
            .overlay_review
            .as_ref()
            .map(|review| localize_overlay_status(&review.status, zh))
            .unwrap_or_else(|| localize_overlay_status("", zh));
        lines.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            md_cell(&group.footprint_name),
            md_cell(&spec),
            localize_status(&group.status, zh),
            md_cell(&group.mount_type),
            group.measured_pin_count,
            group.instance_count,
            group.warnings.len(),
            md_cell(&overlay)
        ));
    }
    lines.push(String::new());

    let bound_groups: Vec<&FcGroupResult> = ordered
        .iter()
        .copied()
        .filter(|group| group.bound)
        .collect();
    if bound_groups.is_empty() {
        lines.push(t(
            "当前没有已绑定规格模板的封装组。",
            "No footprint group is bound to a specification template.",
        ));
        lines.push(String::new());
    }

    for group in bound_groups {
        lines.push(format!(
            "## {} — {}",
            group.footprint_name,
            localize_status(&group.status, zh)
        ));
        lines.push(String::new());
        lines.push(format!(
            "- {}: {} ({})",
            t("规格模板", "Spec template"),
            group.spec_name,
            render_timestamp_utc(group.spec_updated_at)
        ));
        if !group.standard_refs.datasheet.is_empty() || !group.standard_refs.design_spec.is_empty() {
            let mut refs: Vec<String> = Vec::new();
            if !group.standard_refs.datasheet.is_empty() {
                refs.push(format!(
                    "{}: {}",
                    t("规格书", "Datasheet"),
                    format_standard_ref_markdown(&group.standard_refs.datasheet)
                ));
            }
            if !group.standard_refs.design_spec.is_empty() {
                refs.push(format!(
                    "{}: {}",
                    t("封装设计规范", "Footprint design specification"),
                    format_standard_ref_markdown(&group.standard_refs.design_spec)
                ));
            }
            lines.push(format!(
                "- {}: {}",
                t("标准引用", "Standard references"),
                md_cell(&refs.join("; "))
            ));
        }
        if !group.symbol_name.trim().is_empty() {
            lines.push(format!(
                "- {}: {}",
                t("符号定义", "Symbol"),
                md_cell(&group.symbol_name)
            ));
        }
        let refdes_text = if group.refdes.is_empty() {
            "—".to_string()
        } else {
            group.refdes.join(", ")
        };
        lines.push(format!(
            "- {} ({}): {}",
            t("位号", "Refdes"),
            group.refdes.len(),
            md_cell(&refdes_text)
        ));
        lines.push(format!(
            "- {}: {} {}, {} {}",
            t("层分布", "Layers"),
            t("顶层", "top"),
            group.layer_counts.top,
            t("底层", "bottom"),
            group.layer_counts.bottom
        ));
        lines.push(format!(
            "- {}: {}; {}: {}; {}: {}; {}: {}",
            t("安装类型", "Mount type"),
            md_cell(&group.mount_type),
            t("电气引脚数", "Electrical pins"),
            group.measured_pin_count,
            t("定位孔数", "Locating holes"),
            group.locating_hole_count,
            t("符号类别", "Symbol category"),
            localize_symbol_type(&group.symbol_type, zh)
        ));
        lines.push(format!(
            "- {}: {}",
            t("自动判定（未计人工覆盖）", "Automatic status"),
            localize_status(&group.auto_status, zh)
        ));
        if !group.diagnostics.is_empty() {
            lines.push(format!("- {}:", t("诊断", "Diagnostics")));
            for issue in &group.diagnostics {
                lines.push(format!(
                    "  - {}",
                    localize_reason(&issue.code, &issue.detail, zh)
                ));
            }
        }
        let exposed_pins: Vec<String> = group
            .pads
            .iter()
            .enumerate()
            .filter(|(_, pin)| pin.pad_class == FC_PAD_CLASS_EXPOSED)
            .map(|(index, pin)| pin_display_label(pin, index))
            .collect();
        if !exposed_pins.is_empty()
            && !group
                .comparisons
                .iter()
                .any(|item| is_exposed_param_key(&item.key))
        {
            lines.push(format!(
                "- {}: {}",
                t("外露焊盘提示", "Exposed pad notice"),
                if zh {
                    format!(
                        "检测到外露焊盘引脚 {}，当前规格未配置外露焊盘检查参数。",
                        exposed_pins.join(", ")
                    )
                } else {
                    format!(
                        "Exposed pad pin(s) detected ({}), but this spec has no exposed-pad check configured.",
                        exposed_pins.join(", ")
                    )
                }
            ));
        }
        let other_warnings: Vec<&FcWarning> = group
            .warnings
            .iter()
            .filter(|warning| {
                !(warning.code == "unconfigured_category"
                    && warning.category == FC_CATEGORY_EXPOSED)
            })
            .collect();
        if !other_warnings.is_empty() {
            lines.push(format!("- {}:", t("未覆盖类别告警", "Coverage warnings")));
            for warning in other_warnings {
                lines.push(format!("  - {}", md_escape(&localize_warning(warning, zh))));
            }
        }
        lines.push(String::new());

        lines.push(format!(
            "### {}",
            t("参数比较", "Parameter comparison")
        ));
        lines.push(String::new());
        lines.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            t("参数", "Parameter"),
            t("标准来源", "Source"),
            t("对象类别", "Category"),
            t("基准", "Datum"),
            t("期望值 / 范围", "Expected / range"),
            t("实测值", "Measured"),
            t("偏差", "Delta"),
            t("状态", "Status"),
            t("说明", "Notes")
        ));
        lines.push("| :--- | :--- | :--- | :--- | :--- | :--- | ---: | :--- | :--- |".to_string());
        if group.comparisons.is_empty() {
            lines.push(format!(
                "| — | — | — | — | — | — | — | {} | {} |",
                localize_status("not_checked", zh),
                t("未配置检查项", "No checks configured")
            ));
        } else {
            for comparison in &group.comparisons {
                let expected = if !comparison.expected_display.is_empty() {
                    comparison.expected_display.clone()
                } else {
                    comparison.expected_text.clone()
                };
                let datum = if comparison.datum.trim().is_empty() {
                    "—".to_string()
                } else {
                    localize_datum(&comparison.datum, zh)
                };
                lines.push(format!(
                    "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                    md_cell(&report_comparison_label(comparison, zh)),
                    md_cell(&localize_standard_source(&comparison.standard_source, zh)),
                    md_cell(&localize_category(&comparison.category, zh)),
                    md_cell(&datum),
                    md_cell(&expected),
                    comparison_measured_markdown(comparison, zh),
                    format_delta_markdown(comparison),
                    localize_status(&comparison.status, zh),
                    comparison_notes_markdown(comparison, zh)
                ));
            }
        }
        lines.push(String::new());

        for comparison in &group.comparisons {
            if comparison.instance_results.is_empty() {
                continue;
            }
            lines.push(format!(
                "#### {} — {}",
                t("实例明细", "Instance results"),
                report_comparison_label(comparison, zh)
            ));
            lines.push(String::new());
            lines.push(format!(
                "| {} | {} | {} | {} | {} | {} | {} |",
                t("对象", "Object"),
                t("层", "Layer"),
                t("期望", "Expected"),
                t("实测（相对基准）", "Measured (datum relative)"),
                t("局部坐标", "Local coordinates"),
                t("状态", "Status"),
                t("说明", "Notes")
            ));
            lines.push("| :--- | :--- | :--- | :--- | :--- | :--- | :--- |".to_string());
            for item in &comparison.instance_results {
                let expected = if !item.expected_text.trim().is_empty() {
                    item.expected_text.clone()
                } else {
                    comparison.expected_display.clone()
                };
                let local_text = match (item.local_x, item.local_y) {
                    (Some(x), Some(y)) => format!(
                        "({}, {}) {}",
                        format_precision(x, unit_precision(&comparison.unit)),
                        format_precision(y, unit_precision(&comparison.unit)),
                        comparison.unit
                    ),
                    _ => "—".to_string(),
                };
                lines.push(format!(
                    "| {} | {} | {} | {} | {} | {} | {} |",
                    md_cell(&item.label),
                    md_cell(&item.layer),
                    md_cell(&expected),
                    md_cell(&item.measured_text),
                    md_cell(&local_text),
                    localize_status(&item.status, zh),
                    md_cell(&localize_reason(&item.reason_code, &item.reason_detail, zh))
                ));
            }
            lines.push(String::new());
        }

        let overlay_status = group
            .overlay_review
            .as_ref()
            .map(|review| review.status.as_str())
            .unwrap_or("");
        let overlay_note = group
            .overlay_review
            .as_ref()
            .map(|review| review.note.trim())
            .unwrap_or("");
        lines.push(format!(
            "- {}: {}{}",
            t("叠图人工结论", "Overlay review"),
            localize_overlay_status(overlay_status, zh),
            if overlay_note.is_empty() {
                String::new()
            } else {
                format!(" — {}", overlay_note)
            }
        ));

        if !group.manual_distances.is_empty() {
            lines.push(String::new());
            lines.push(format!("### {}", t("人工测距记录", "Manual distance records")));
            lines.push(String::new());
            lines.push(format!(
                "| {} | {} | {} | {} | {} |",
                t("名称", "Label"),
                t("实测值", "Measured"),
                t("期望值", "Expected"),
                t("单位", "Unit"),
                t("备注", "Notes")
            ));
            lines.push("| :--- | ---: | ---: | :--- | :--- |".to_string());
            for record in &group.manual_distances {
                let measured = record
                    .measured
                    .map(format_free_number)
                    .unwrap_or_else(|| "—".to_string());
                let expected = record
                    .expected
                    .map(format_free_number)
                    .unwrap_or_else(|| "—".to_string());
                lines.push(format!(
                    "| {} | {} | {} | {} | {} |",
                    md_cell(&record.label),
                    measured,
                    expected,
                    md_cell(&record.unit),
                    md_cell(&record.notes)
                ));
            }
        }
        lines.push(String::new());
    }

    lines.push(format!(
        "> {}",
        t(
            "规格书截图副本保存在本地规格模板目录中，不包含在本检查报告中。",
            "Datasheet screenshot copies stay in the local specification template directory and are not embedded in this inspection report."
        )
    ));
    lines.push(String::new());
    lines.join("\n")
}

fn normalize_path_lexically(path: &Path) -> PathBuf {
    let base = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_default()
            .join(path)
    };
    let resolved = if base.exists() {
        fs::canonicalize(&base).unwrap_or(base)
    } else {
        let parent = base.parent();
        let file_name = base.file_name().map(|name| name.to_os_string());
        match (parent, file_name) {
            (Some(parent), Some(file_name)) if parent.exists() => {
                fs::canonicalize(parent)
                    .map(|canonical| canonical.join(file_name))
                    .unwrap_or(base)
            }
            _ => base,
        }
    };
    let mut normalized = PathBuf::new();
    for component in resolved.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn path_is_inside_or_equal_case_insensitive(child: &Path, parent: &Path) -> bool {
    let child_text = normalize_path_lexically(child)
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
    let parent_text = normalize_path_lexically(parent)
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
    let parent_trimmed = parent_text.trim_end_matches('/').to_string();
    if parent_trimmed.is_empty() {
        return false;
    }
    child_text == parent_trimmed || child_text.starts_with(&format!("{parent_trimmed}/"))
}

fn prepare_report_for_export(
    state: &FootprintCheckState,
    mut report: FcEvaluationReport,
) -> CommandResult<FcEvaluationReport> {
    let snapshot_id = report.snapshot_id.trim().to_string();
    if snapshot_id.is_empty() {
        return Err(fc_error(
            "FC_REPORT_INVALID",
            "Footprint Check report is missing its board snapshot id.",
            String::new(),
        ));
    }
    let snapshot = state.snapshot_by_id(&snapshot_id).ok_or_else(|| {
        fc_error(
            "FC_SNAPSHOT_NOT_FOUND",
            "The board snapshot for this Footprint Check report is no longer current. Refresh the board and run the check again.",
            format!("No cached snapshot with id '{snapshot_id}'."),
        )
    })?;
    report.snapshot_id = snapshot.snapshot_id;
    report.design_path = snapshot.design_path;
    Ok(report)
}

fn export_report_to_path(
    report: &FcEvaluationReport,
    format: &str,
    output_path: &str,
    locale: &str,
) -> CommandResult<FcReportExportResult> {
    let format_normalized = trim_lower(format);
    if !matches!(format_normalized.as_str(), "json" | "markdown" | "md") {
        return Err(fc_error(
            "FC_EXPORT_FORMAT_UNSUPPORTED",
            "Footprint Check report export format must be JSON or Markdown.",
            format.to_string(),
        ));
    }
    let output_path_trimmed = output_path.trim();
    if output_path_trimmed.is_empty() {
        return Err(fc_error(
            "FC_EXPORT_PATH_EMPTY",
            "Report export file path is empty.",
            String::new(),
        ));
    }
    let destination = PathBuf::from(output_path_trimmed);
    let design_path = report.design_path.trim();
    if design_path.is_empty() {
        return Err(fc_error(
            "FC_EXPORT_BOARD_DIR",
            "Report export path cannot be verified because the board path is unavailable.",
            String::new(),
        ));
    }
    let board_path = Path::new(design_path);
    if !board_path.is_absolute() {
        return Err(fc_error(
            "FC_EXPORT_BOARD_DIR",
            "Report export path cannot be verified because the board path is not absolute.",
            format!("Design: {design_path}"),
        ));
    }
    let board_dir = board_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| {
            fc_error(
                "FC_EXPORT_BOARD_DIR",
                "Report export path cannot be verified because the board directory is unavailable.",
                format!("Design: {design_path}"),
            )
        })?;
    if path_is_inside_or_equal_case_insensitive(&destination, board_dir) {
        return Err(fc_error(
            "FC_EXPORT_BOARD_DIR",
            "Report export path must not be inside the board directory.",
            format!(
                "Design: {design_path}; export: {output_path_trimmed}"
            ),
        ));
    }
    let content = if format_normalized == "json" {
        let document = FcReportExportDoc {
            format: FC_REPORT_FORMAT.to_string(),
            version: FC_REPORT_VERSION,
            exported_at: now_ms(),
            report: report.clone(),
        };
        let mut json = serde_json::to_string_pretty(&document).map_err(|error| {
            fc_error(
                "FC_SERIALIZE_FAILED",
                "Failed to serialize the Footprint Check report.",
                error.to_string(),
            )
        })?;
        json.push('\n');
        json
    } else {
        render_markdown_report(report, locale)
    };
    settings::ensure_parent_dir(&destination)?;
    fs::write(&destination, content.as_bytes()).map_err(|error| {
        fc_error(
            "FC_EXPORT_WRITE_FAILED",
            "Failed to write the Footprint Check report file.",
            format!("{}: {error}", destination.display()),
        )
    })?;
    Ok(FcReportExportResult {
        output_path: destination.to_string_lossy().to_string(),
        bytes_written: content.len() as u64,
    })
}

// -- State, bridge and Tauri commands ---------------------------------------

#[derive(Clone)]
pub struct FootprintCheckState {
    cancel_flag: Arc<AtomicBool>,
    snapshot: Arc<Mutex<Option<FcBoardSnapshot>>>,
}

impl Default for FootprintCheckState {
    fn default() -> Self {
        Self::new()
    }
}

impl FootprintCheckState {
    pub fn new() -> Self {
        Self {
            cancel_flag: Arc::new(AtomicBool::new(false)),
            snapshot: Arc::new(Mutex::new(None)),
        }
    }

    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    fn begin_read(&self) -> Arc<AtomicBool> {
        self.cancel_flag.store(false, Ordering::SeqCst);
        self.cancel_flag.clone()
    }

    fn store_snapshot(&self, snapshot: FcBoardSnapshot) {
        let mut guard = self
            .snapshot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(snapshot);
    }

    fn snapshot_by_id(&self, snapshot_id: &str) -> Option<FcBoardSnapshot> {
        let guard = self
            .snapshot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .as_ref()
            .filter(|snapshot| snapshot.snapshot_id == snapshot_id)
            .cloned()
    }
}

fn read_board_inner(app: &AppHandle, state: &FootprintCheckState) -> CommandResult<FcBoardSnapshot> {
    let cancel_flag = state.begin_read();
    let temp_path = crate::util::ascii_temp_dir().join(format!(
        "boomflow_footprint_check_{}.json",
        Uuid::new_v4().simple()
    ));
    if let Some(parent) = temp_path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            fc_error(
                "FC_DIR_CREATE_FAILED",
                "Failed to create the Footprint Check temp directory.",
                format!("{}: {error}", parent.display()),
            )
        })?;
    }
    let cleanup = |path: &Path| {
        let _ = fs::remove_file(path);
    };
    let _ = app.emit(
        FC_PROGRESS_EVENT,
        json!({"phase": "reading", "current": 0, "total": 0}),
    );
    let expression = format!(
        "boomflow_FootprintCheck_ReadBoard({})",
        bridge::to_skill_path_literal(&temp_path.to_string_lossy())
    );
    let bridge_result = match bridge::execute_allegro_expression(
        app,
        &expression,
        Some(FC_SKILL_TOOL),
        Some(FC_SKILL_GUARD),
        false,
        180_000,
    ) {
        Ok(result) => result,
        Err(error) => {
            cleanup(&temp_path);
            return Err(error);
        }
    };
    let status_value = match parse_skill_json_ok(
        &bridge_result,
        "FC_SKILL_RESULT_INVALID",
        "Allegro returned an invalid Footprint Check response.",
        "FC_BOARD_READ_FAILED",
        "Allegro could not read the current board.",
    ) {
        Ok(value) => value,
        Err(error) => {
            cleanup(&temp_path);
            return Err(error);
        }
    };
    if cancel_flag.load(Ordering::SeqCst) {
        cleanup(&temp_path);
        return Err(fc_error(
            "FC_CANCELLED",
            "Footprint Check board read was cancelled.",
            String::new(),
        ));
    }
    let bytes = match fs::read(&temp_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            cleanup(&temp_path);
            return Err(fc_error(
                "FC_READ_FAILED",
                "Failed to read the Footprint Check board snapshot file.",
                format!("{}: {error}", temp_path.display()),
            ));
        }
    };
    cleanup(&temp_path);
    let skill: SkillBoardSnapshot = serde_json::from_slice(&bytes).map_err(|error| {
        fc_error(
            "FC_SKILL_RESULT_INVALID",
            "Allegro returned an invalid Footprint Check snapshot.",
            format!("{error}; status: {status_value}"),
        )
    })?;
    let captured_at = now_ms();
    let snapshot_id = Uuid::new_v4().to_string();
    let app_version = env!("CARGO_PKG_VERSION").to_string();
    let snapshot = build_snapshot_from_skill(skill, snapshot_id, captured_at, app_version)?;
    if cancel_flag.load(Ordering::SeqCst) {
        return Err(fc_error(
            "FC_CANCELLED",
            "Footprint Check board read was cancelled.",
            String::new(),
        ));
    }
    state.store_snapshot(snapshot.clone());
    let _ = app.emit(
        FC_PROGRESS_EVENT,
        json!({
            "phase": "done",
            "current": snapshot.unique_group_count,
            "total": snapshot.unique_group_count
        }),
    );
    Ok(snapshot)
}

#[tauri::command]
pub async fn fc_read_board(app: AppHandle) -> CommandResult<FcBoardSnapshot> {
    let state = app.state::<FootprintCheckState>().inner().clone();
    run_blocking_command(move || read_board_inner(&app, &state)).await
}

#[tauri::command]
pub fn fc_cancel_board_read(app: AppHandle) -> CommandResult<bool> {
    app.state::<FootprintCheckState>().request_cancel();
    Ok(true)
}

#[tauri::command]
pub async fn fc_list_templates(app: AppHandle) -> CommandResult<Vec<FcTemplateSummary>> {
    run_blocking_command(move || {
        let dir = template_dir(&app)?;
        list_templates_in(&dir)
    })
    .await
}

#[tauri::command]
pub async fn fc_get_template(app: AppHandle, payload: Value) -> CommandResult<FcTemplate> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        get_template_in(&dir, &id)
    })
    .await
}

#[tauri::command]
pub async fn fc_save_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<FcTemplateSaveResult> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            fc_error(
                "FC_TEMPLATE_MISSING",
                "No Footprint Check template was provided.",
                "Expected payload.template.",
            )
        })?;
        let template: FcTemplate = serde_json::from_value(template_value).map_err(|error| {
            fc_error(
                "FC_TEMPLATE_INVALID",
                "Footprint Check template is invalid.",
                error.to_string(),
            )
        })?;
        let pending_value = payload
            .get("pendingImages")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        let pending_images: Vec<FcPendingImage> =
            serde_json::from_value(pending_value).map_err(|error| {
                fc_error(
                    "FC_TEMPLATE_INVALID",
                    "Footprint Check pending images are invalid.",
                    error.to_string(),
                )
            })?;
        let dir = template_dir(&app)?;
        save_template_in(&dir, template, pending_images)
    })
    .await
}

#[tauri::command]
pub async fn fc_delete_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<FcDeleteTemplateResult> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        delete_template_in(&dir, &id)
    })
    .await
}

#[tauri::command]
pub async fn fc_duplicate_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<FcTemplateSaveResult> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let name = payload.get("name").and_then(Value::as_str);
        let dir = template_dir(&app)?;
        duplicate_template_in(&dir, &id, name)
    })
    .await
}

#[tauri::command]
pub async fn fc_get_template_image(
    app: AppHandle,
    payload: Value,
) -> CommandResult<FcTemplateImagePayload> {
    run_blocking_command(move || {
        let template_id = string_field(&payload, "templateId", "");
        let image_id = string_field(&payload, "imageId", "");
        let dir = template_dir(&app)?;
        get_template_image_in(&dir, &template_id, &image_id)
    })
    .await
}

#[tauri::command]
pub async fn fc_export_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<FcTemplateExportResult> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let include_images = payload
            .get("includeImages")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let dir = template_dir(&app)?;
        export_template_in(&dir, &id, include_images)
    })
    .await
}

#[tauri::command]
pub async fn fc_import_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<FcImportTemplateResult> {
    run_blocking_command(move || {
        let content = payload.get("content").and_then(Value::as_str).unwrap_or("");
        if content.is_empty() {
            return Err(fc_error(
                "FC_IMPORT_EMPTY",
                "Footprint Check template JSON is empty.",
                String::new(),
            ));
        }
        let name_override = payload.get("name").and_then(Value::as_str);
        let dir = template_dir(&app)?;
        import_template_in(&dir, content, name_override)
    })
    .await
}

#[tauri::command]
pub async fn fc_evaluate(app: AppHandle, payload: Value) -> CommandResult<FcEvaluationReport> {
    let state = app.state::<FootprintCheckState>().inner().clone();
    let input: FcEvaluateInput = serde_json::from_value(payload).map_err(|error| {
        fc_error(
            "FC_EVAL_INPUT_INVALID",
            "Footprint Check evaluation input is invalid.",
            error.to_string(),
        )
    })?;
    let snapshot_id = input.snapshot_id.trim().to_string();
    if snapshot_id.is_empty() {
        return Err(fc_error(
            "FC_EVAL_INPUT_INVALID",
            "Board snapshot id is required.",
            String::new(),
        ));
    }
    let snapshot = state.snapshot_by_id(&snapshot_id).ok_or_else(|| {
        fc_error(
            "FC_SNAPSHOT_NOT_FOUND",
            "The board snapshot is no longer available. Refresh the current board.",
            format!("No cached snapshot with id '{snapshot_id}'."),
        )
    })?;
    run_blocking_command(move || {
        let mut input = input;
        input.snapshot_id = snapshot_id;
        let dir = template_dir(&app)?;
        evaluate_report_for_snapshot(&dir, &snapshot, &input)
    })
    .await
}

#[tauri::command]
pub async fn fc_export_report(
    app: AppHandle,
    payload: Value,
) -> CommandResult<FcReportExportResult> {
    let state = app.state::<FootprintCheckState>().inner().clone();
    run_blocking_command(move || {
        let format = string_field(&payload, "format", "");
        let output_path = string_field(&payload, "outputPath", "");
        let locale = string_field(&payload, "locale", "en");
        let report_value = payload.get("report").cloned().ok_or_else(|| {
            fc_error(
                "FC_REPORT_MISSING",
                "No Footprint Check report was provided for export.",
                "Expected payload.report.",
            )
        })?;
        let report: FcEvaluationReport = serde_json::from_value(report_value).map_err(|error| {
            fc_error(
                "FC_REPORT_INVALID",
                "Footprint Check report is invalid.",
                error.to_string(),
            )
        })?;
        let report = prepare_report_for_export(&state, report)?;
        export_report_to_path(&report, &format, &output_path, &locale)
    })
    .await
}

// ==== SECTION: TESTS ====

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    struct TempWorkspace {
        path: PathBuf,
    }

    impl TempWorkspace {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "boomflow_fpcheck_test_{name}_{}",
                Uuid::new_v4().simple()
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn dir(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempWorkspace {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let pixels = vec![180u8; (width * height * 4) as usize];
        let mut out = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut out);
        encoder
            .write_image(
                &pixels,
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        out
    }

    fn encoded_image_fixture(format: image::ImageFormat, width: u32, height: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        let image = image::RgbImage::from_pixel(width, height, image::Rgb([180, 60, 20]));
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut out, format)
            .unwrap();
        out.into_inner()
    }

    fn jpeg_fixture() -> Vec<u8> {
        encoded_image_fixture(image::ImageFormat::Jpeg, 32, 16)
    }

    fn webp_fixture() -> Vec<u8> {
        encoded_image_fixture(image::ImageFormat::WebP, 2, 3)
    }

    fn bmp_fixture() -> Vec<u8> {
        encoded_image_fixture(image::ImageFormat::Bmp, 2, 2)
    }

    fn base_template(name: &str, footprint: &str) -> FcTemplate {
        FcTemplate {
            schema_version: FC_TEMPLATE_SCHEMA_VERSION,
            name: name.to_string(),
            footprint_name: footprint.to_string(),
            description: "Datasheet recommended land pattern".to_string(),
            mount_type: "SMD".to_string(),
            pin_count_expected: Some(4),
            unit: "mm".to_string(),
            ..FcTemplate::default()
        }
    }

    fn numeric_parameter(
        key: &str,
        label: &str,
        expected: Option<f64>,
        tolerance: Option<f64>,
        min: Option<f64>,
        max: Option<f64>,
    ) -> FcParameter {
        FcParameter {
            key: key.to_string(),
            label: label.to_string(),
            kind: "numeric".to_string(),
            expected,
            tolerance,
            min,
            max,
            expected_text: String::new(),
            unit: "mm".to_string(),
            enabled: true,
            notes: String::new(),
            ..FcParameter::default()
        }
    }

    fn shape_parameter_with_key(key: &str, expected_text: &str) -> FcParameter {
        FcParameter {
            key: key.to_string(),
            label: if key == "padShape" {
                "Pad shape".to_string()
            } else {
                "Exposed pad shape".to_string()
            },
            kind: "enum".to_string(),
            expected: None,
            tolerance: None,
            min: None,
            max: None,
            expected_text: expected_text.to_string(),
            unit: String::new(),
            enabled: true,
            notes: String::new(),
            ..FcParameter::default()
        }
    }

    fn shape_parameter(expected_text: &str) -> FcParameter {
        shape_parameter_with_key("padShape", expected_text)
    }

    fn save_template_with_image(
        dir: &Path,
        name: &str,
        footprint: &str,
    ) -> (FcTemplate, Vec<u8>) {
        let png = png_bytes(3, 2);
        let mut template = base_template(name, footprint);
        template.parameters.push(numeric_parameter(
            "padWidth",
            "Pad width",
            Some(0.28),
            Some(0.05),
            None,
            None,
        ));
        let mut image = FcReferenceImage {
            id: "img_one".to_string(),
            file_name: "datasheet.png".to_string(),
            ..FcReferenceImage::default()
        };
        image.overlay_state.opacity = 0.45;
        image.overlay_state.rotation_deg = 90.0;
        image.overlay_state.flip_x = true;
        image.overlay_state.offset_x = 1.25;
        image.overlay_state.mm_per_px = 0.0125;
        image.overlay_state.on_top = true;
        image.overlay_state.calibration.image_points = vec![[10.0, 20.0], [110.0, 20.0]];
        image.overlay_state.calibration.footprint_points = vec![[0.0, 0.0], [5.0, 0.0]];
        template.reference_images.push(image);
        let saved = save_template_in(
            dir,
            template,
            vec![FcPendingImage {
                id: "img_one".to_string(),
                file_name: "C:\\temp\\datasheet.png".to_string(),
                data_base64: base64_encode(&png),
            }],
        )
        .unwrap();
        (saved.template, png)
    }

    #[test]
    fn base64_roundtrip_and_validation() {
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_decode("Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(base64_decode("Zg==").unwrap(), b"f");
        assert_eq!(base64_decode("Zm8=").unwrap(), b"fo");
        assert_eq!(base64_decode("Zg").unwrap(), b"f");
        assert!(base64_decode("!!!!").is_err());
        assert!(base64_decode("Zg==Zg==").is_err());
        assert!(base64_decode("").is_err());
        let random: Vec<u8> = (0..=255u8).collect();
        assert_eq!(base64_decode(&base64_encode(&random)).unwrap(), random);
    }

    #[test]
    fn image_validation_accepts_supported_formats_and_rejects_invalid_payloads() {
        let png = png_bytes(4, 3);
        let validated = validate_image_bytes(png.clone()).unwrap();
        assert_eq!(validated.mime_type, "image/png");
        assert_eq!(validated.extension, "png");
        assert_eq!((validated.width, validated.height), (4, 3));
        assert_eq!(validated.sha256.len(), 64);

        let jpeg = validate_image_bytes(jpeg_fixture()).unwrap();
        assert_eq!(jpeg.mime_type, "image/jpeg");
        assert_eq!((jpeg.width, jpeg.height), (32, 16));

        let webp = validate_image_bytes(webp_fixture()).unwrap();
        assert_eq!(webp.mime_type, "image/webp");
        assert_eq!((webp.width, webp.height), (2, 3));

        let bmp = validate_image_bytes(bmp_fixture()).unwrap();
        assert_eq!(bmp.mime_type, "image/bmp");
        assert_eq!((bmp.width, bmp.height), (2, 2));

        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"></svg>".to_vec();
        assert!(validate_image_bytes(svg)
            .unwrap_err()
            .contains("Unsupported image format"));
        assert!(validate_image_bytes(png[..20].to_vec()).is_err());
        let mut truncated_jpeg = jpeg_fixture();
        truncated_jpeg.pop();
        assert!(validate_image_bytes(truncated_jpeg).is_err());
        let mut truncated_webp = webp_fixture();
        truncated_webp.pop();
        assert!(validate_image_bytes(truncated_webp).is_err());
        let mut truncated_bmp = bmp_fixture();
        truncated_bmp.truncate(60);
        assert!(validate_image_bytes(truncated_bmp).is_err());

        let oversize = vec![0u8; FC_MAX_IMAGE_BYTES + 1];
        assert!(validate_image_bytes(oversize)
            .unwrap_err()
            .contains("10 MB"));
    }

    #[test]
    fn template_storage_roundtrip_updates_backup_and_cleans_removed_images() {
        let workspace = TempWorkspace::new("storage_roundtrip");
        let dir = workspace.dir();
        let png = png_bytes(3, 2);
        let mut template = base_template("QFN-32 spec", "QFN50P500X500X80-33N");
        template.parameters.push(numeric_parameter(
            "padWidth",
            "Pad width",
            Some(0.28),
            Some(0.05),
            None,
            None,
        ));
        let mut overlay = FcOverlayState::default();
        overlay.opacity = 0.45;
        overlay.rotation_deg = 90.0;
        overlay.flip_x = true;
        overlay.offset_x = 1.25;
        overlay.scale = 1.5;
        overlay.mm_per_px = 0.0125;
        overlay.on_top = true;
        overlay.calibration.image_points = vec![[10.0, 20.0], [110.0, 20.0]];
        overlay.calibration.footprint_points = vec![[0.0, 0.0], [5.0, 0.0]];
        template.reference_images.push(FcReferenceImage {
            id: "img_one".to_string(),
            file_name: "datasheet.png".to_string(),
            overlay_state: overlay.clone(),
            ..FcReferenceImage::default()
        });
        let saved = save_template_in(
            dir,
            template,
            vec![FcPendingImage {
                id: "img_one".to_string(),
                file_name: "C:\\temp\\datasheet.png".to_string(),
                data_base64: base64_encode(&png),
            }],
        )
        .unwrap();
        let saved_template = saved.template;
        assert!(saved_template.id.starts_with("fcs_"));
        assert!(saved_template.created_at > 0);
        assert_eq!(saved_template.reference_images.len(), 1);
        let image = &saved_template.reference_images[0];
        assert_eq!(image.file_name, "datasheet.png");
        assert_eq!(image.mime_type, "image/png");
        assert_eq!(image.size_bytes, png.len() as u64);
        assert_eq!((image.width, image.height), (3, 2));
        assert_eq!(image.sha256, sha256_hex(&png));
        assert_eq!(
            image.stored_file,
            format!("images/{}/img_one.png", saved_template.id)
        );
        assert_eq!(image.overlay_state, overlay);
        let image_path = dir.join(&image.stored_file);
        assert!(image_path.is_file());
        assert_eq!(fs::read(&image_path).unwrap(), png);
        assert!(template_file_path(dir, &saved_template.id).is_file());
        assert!(index_path(dir).is_file());

        let loaded = get_template_in(dir, &saved_template.id).unwrap();
        assert_eq!(loaded, saved_template);
        let payload = get_template_image_in(dir, &saved_template.id, "img_one").unwrap();
        assert_eq!(payload.mime_type, "image/png");
        assert_eq!(base64_decode(&payload.data_base64).unwrap(), png);
        let list = list_templates_in(dir).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "QFN-32 spec");
        assert_eq!(list[0].enabled_parameter_count, 1);
        assert_eq!(list[0].reference_image_count, 1);

        let mut updated = saved_template.clone();
        updated.name = "QFN-32 spec v2".to_string();
        updated.reference_images[0].overlay_state.opacity = 0.3;
        let saved2 = save_template_in(dir, updated, Vec::new()).unwrap();
        assert_eq!(saved2.template.created_at, saved_template.created_at);
        assert!(saved2.template.updated_at >= saved_template.updated_at);
        let bak_path = backup_path(&template_file_path(dir, &saved_template.id));
        assert!(bak_path.is_file());
        let bak_value: Value = serde_json::from_slice(&fs::read(&bak_path).unwrap()).unwrap();
        assert_eq!(bak_value["name"], "QFN-32 spec");
        assert_eq!(
            get_template_in(dir, &saved_template.id)
                .unwrap()
                .reference_images[0]
                .overlay_state
                .opacity,
            0.3
        );

        let mut removed = saved2.template.clone();
        removed.reference_images.clear();
        let saved3 = save_template_in(dir, removed, Vec::new()).unwrap();
        assert!(saved3.template.reference_images.is_empty());
        assert!(!image_path.exists());

        fs::remove_file(index_path(dir)).unwrap();
        let rebuilt = list_templates_in(dir).unwrap();
        assert_eq!(rebuilt.len(), 1);
        assert!(index_path(dir).is_file());
    }

    #[test]
    fn template_duplicate_and_delete_keep_image_copies_independent() {
        let workspace = TempWorkspace::new("duplicate_delete");
        let dir = workspace.dir();
        let (source, png) = save_template_with_image(dir, "Original", "FP-ORIG");
        let duplicate = duplicate_template_in(dir, &source.id, Some("Copy Spec")).unwrap();
        assert_ne!(duplicate.template.id, source.id);
        assert_eq!(duplicate.template.name, "Copy Spec");
        assert_eq!(duplicate.template.reference_images.len(), 1);
        let copy_stored = &duplicate.template.reference_images[0].stored_file;
        assert_eq!(
            copy_stored,
            &format!("images/{}/img_one.png", duplicate.template.id)
        );
        let copy_path = dir.join(copy_stored);
        assert!(copy_path.is_file());
        assert_eq!(fs::read(&copy_path).unwrap(), png);

        let deleted_copy = delete_template_in(dir, &duplicate.template.id).unwrap();
        assert_eq!(deleted_copy.deleted, duplicate.template.id);
        assert!(!template_file_path(dir, &duplicate.template.id).exists());
        assert!(!copy_path.exists());
        assert!(!template_images_dir(dir, &duplicate.template.id).exists());
        assert!(dir.join(&source.reference_images[0].stored_file).is_file());
        assert_eq!(get_template_in(dir, &source.id).unwrap(), source);

        delete_template_in(dir, &source.id).unwrap();
        assert!(list_templates_in(dir).unwrap().is_empty());
        assert!(!dir.join(&source.reference_images[0].stored_file).exists());
        assert!(!template_images_dir(dir, &source.id).exists());
    }

    #[test]
    fn template_storage_reports_corrupt_files_without_overwriting_them() {
        let workspace = TempWorkspace::new("corrupt");
        let dir = workspace.dir();
        let bad_path = dir.join("fcs_bad.json");
        fs::write(&bad_path, "{ not valid json").unwrap();
        let error = list_templates_in(dir).unwrap_err();
        assert_eq!(error.code, "FC_PARSE_FAILED");
        assert_eq!(fs::read_to_string(&bad_path).unwrap(), "{ not valid json");

        let workspace2 = TempWorkspace::new("schema");
        let mut template = base_template("Bad schema", "FP");
        template.schema_version = 99;
        let error = save_template_in(workspace2.dir(), template, Vec::new()).unwrap_err();
        assert_eq!(error.code, "FC_TEMPLATE_SCHEMA_UNSUPPORTED");
    }

    #[test]
    fn template_import_export_roundtrip_with_and_without_embedded_images() {
        let source_ws = TempWorkspace::new("export_source");
        let (source, png) = save_template_with_image(source_ws.dir(), "Source Spec", "FP-1");

        let exported_with = export_template_in(source_ws.dir(), &source.id, true).unwrap();
        assert!(exported_with.include_images);
        assert_eq!(exported_with.image_count, 1);
        assert!(exported_with.suggested_file_name.ends_with(".json"));
        let doc_value: Value = serde_json::from_str(&exported_with.content).unwrap();
        assert_eq!(doc_value["format"], FC_EXPORT_FORMAT);
        assert_eq!(doc_value["formatVersion"], 1);
        assert_eq!(doc_value["embeddedImages"].as_array().unwrap().len(), 1);

        let target_ws = TempWorkspace::new("import_target");
        let imported = import_template_in(
            target_ws.dir(),
            &exported_with.content,
            Some("Imported Spec"),
        )
        .unwrap();
        assert_eq!(imported.template.name, "Imported Spec");
        assert_ne!(imported.template.id, source.id);
        assert_eq!(imported.images_imported, 1);
        assert_eq!(imported.images_skipped, 0);
        assert_eq!(imported.template.parameters.len(), 1);
        assert_eq!(imported.template.reference_images.len(), 1);
        let imported_image = &imported.template.reference_images[0];
        assert_eq!(
            imported_image.stored_file,
            format!("images/{}/img_one.png", imported.template.id)
        );
        let imported_payload =
            get_template_image_in(target_ws.dir(), &imported.template.id, "img_one").unwrap();
        assert_eq!(base64_decode(&imported_payload.data_base64).unwrap(), png);
        assert_eq!(
            imported_image.overlay_state,
            source.reference_images[0].overlay_state
        );

        let exported_without = export_template_in(source_ws.dir(), &source.id, false).unwrap();
        assert!(!exported_without.include_images);
        assert_eq!(exported_without.image_count, 0);
        let target_ws2 = TempWorkspace::new("import_without_images");
        let imported_without =
            import_template_in(target_ws2.dir(), &exported_without.content, None).unwrap();
        assert_eq!(imported_without.images_imported, 0);
        assert_eq!(imported_without.images_skipped, 1);
        assert!(imported_without.template.reference_images.is_empty());
        assert_eq!(imported_without.template.parameters.len(), 1);
        assert_eq!(imported_without.template.name, "Source Spec");
    }

    #[test]
    fn template_import_is_path_safe_and_rejects_invalid_content() {
        let source_ws = TempWorkspace::new("import_security_source");
        let (source, _) = save_template_with_image(source_ws.dir(), "Secure Spec", "FP-SEC");
        let exported = export_template_in(source_ws.dir(), &source.id, true).unwrap();

        let mut doc: Value = serde_json::from_str(&exported.content).unwrap();
        doc["template"]["referenceImages"][0]["storedFile"] = Value::String("../../escape.png".to_string());
        doc["template"]["id"] = Value::String("../../evil".to_string());
        let tampered = serde_json::to_string(&doc).unwrap();
        let target_ws = TempWorkspace::new("import_security_target");
        let imported = import_template_in(target_ws.dir(), &tampered, None).unwrap();
        assert_ne!(imported.template.id, "../../evil");
        assert_eq!(imported.images_imported, 1);
        assert!(!target_ws.dir().parent().unwrap().join("escape.png").exists());
        let stored = &imported.template.reference_images[0].stored_file;
        assert!(stored.starts_with("images/fcs_"));
        assert!(target_ws.dir().join(stored).is_file());

        let mut bad_image_doc: Value = serde_json::from_str(&exported.content).unwrap();
        bad_image_doc["embeddedImages"][0]["dataBase64"] =
            Value::String(base64_encode(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"));
        let bad_image_ws = TempWorkspace::new("import_bad_image");
        let error = import_template_in(
            bad_image_ws.dir(),
            &serde_json::to_string(&bad_image_doc).unwrap(),
            None,
        )
        .unwrap_err();
        assert_eq!(error.code, "FC_IMAGE_INVALID");
        assert!(list_templates_in(bad_image_ws.dir()).unwrap().is_empty());

        let mut bad_base64_doc: Value = serde_json::from_str(&exported.content).unwrap();
        bad_base64_doc["embeddedImages"][0]["dataBase64"] = Value::String("!!!!".to_string());
        let error = import_template_in(
            bad_image_ws.dir(),
            &serde_json::to_string(&bad_base64_doc).unwrap(),
            None,
        )
        .unwrap_err();
        assert_eq!(error.code, "FC_IMAGE_BASE64_INVALID");

        let mut bad_version: Value = serde_json::from_str(&exported.content).unwrap();
        bad_version["formatVersion"] = Value::Number(2.into());
        let error =
            import_template_in(bad_image_ws.dir(), &serde_json::to_string(&bad_version).unwrap(), None)
                .unwrap_err();
        assert_eq!(error.code, "FC_IMPORT_VERSION_UNSUPPORTED");

        let mut bad_format: Value = serde_json::from_str(&exported.content).unwrap();
        bad_format["format"] = Value::String("unknown".to_string());
        let error =
            import_template_in(bad_image_ws.dir(), &serde_json::to_string(&bad_format).unwrap(), None)
                .unwrap_err();
        assert_eq!(error.code, "FC_IMPORT_FORMAT_UNSUPPORTED");

        let mut bad_schema: Value = serde_json::from_str(&exported.content).unwrap();
        bad_schema["template"]["schemaVersion"] = Value::Number(3.into());
        let error =
            import_template_in(bad_image_ws.dir(), &serde_json::to_string(&bad_schema).unwrap(), None)
                .unwrap_err();
        assert_eq!(error.code, "FC_IMPORT_VERSION_UNSUPPORTED");

        let mut missing_schema: Value = serde_json::from_str(&exported.content).unwrap();
        missing_schema["template"]
            .as_object_mut()
            .unwrap()
            .remove("schemaVersion");
        let missing_schema_ws = TempWorkspace::new("import_missing_schema");
        let error = import_template_in(
            missing_schema_ws.dir(),
            &serde_json::to_string(&missing_schema).unwrap(),
            None,
        )
        .unwrap_err();
        assert_eq!(error.code, "FC_IMPORT_PARSE_FAILED");
        assert!(list_templates_in(missing_schema_ws.dir()).unwrap().is_empty());

        let raw_template_without_images =
            serde_json::to_string(&serde_json::json!({"schemaVersion": 1, "name": "Raw", "footprintName": "FP-RAW", "unit": "mm", "referenceImages": [{"id": "img_x", "storedFile": "../../x.png", "mimeType": "image/png"}], "parameters": []})).unwrap();
        let raw_ws = TempWorkspace::new("import_raw");
        let raw_imported = import_template_in(raw_ws.dir(), &raw_template_without_images, None).unwrap();
        assert_eq!(raw_imported.images_skipped, 1);
        assert!(raw_imported.template.reference_images.is_empty());
    }

    #[test]
    fn reference_image_limits_are_enforced() {
        let nine: Vec<FcReferenceImage> = (0..9)
            .map(|index| FcReferenceImage {
                id: format!("img_{index}"),
                size_bytes: 1,
                ..FcReferenceImage::default()
            })
            .collect();
        assert_eq!(
            validate_reference_image_limits(&nine).unwrap_err().code,
            "FC_IMAGE_COUNT_LIMIT"
        );
        let heavy: Vec<FcReferenceImage> = (0..3)
            .map(|index| FcReferenceImage {
                id: format!("img_{index}"),
                size_bytes: 8 * 1024 * 1024,
                ..FcReferenceImage::default()
            })
            .collect();
        assert_eq!(
            validate_reference_image_limits(&heavy).unwrap_err().code,
            "FC_IMAGE_TOTAL_TOO_LARGE"
        );
    }

    #[test]
    fn missing_pending_image_and_duplicate_pending_ids_are_rejected() {
        let workspace = TempWorkspace::new("pending_errors");
        let mut template = base_template("Missing image", "FP");
        template.reference_images.push(FcReferenceImage {
            id: "img_missing".to_string(),
            ..FcReferenceImage::default()
        });
        let error = save_template_in(workspace.dir(), template, Vec::new()).unwrap_err();
        assert_eq!(error.code, "FC_IMAGE_PENDING_MISSING");

        let template2 = base_template("Dup pending", "FP");
        let png = base64_encode(&png_bytes(1, 1));
        let error = save_template_in(
            workspace.dir(),
            template2,
            vec![
                FcPendingImage {
                    id: "img_dup".to_string(),
                    file_name: "a.png".to_string(),
                    data_base64: png.clone(),
                },
                FcPendingImage {
                    id: "img_dup".to_string(),
                    file_name: "b.png".to_string(),
                    data_base64: png,
                },
            ],
        )
        .unwrap_err();
        assert_eq!(error.code, "FC_IMAGE_ID_INVALID");
    }

// ==== TESTS PART 2 ====

    fn skill_pin(
        number: &str,
        x_mm: f64,
        y_mm: f64,
        rotation_deg: f64,
        pad_width_mm: f64,
        pad_height_mm: f64,
        pad_figure: &str,
    ) -> SkillPin {
        SkillPin {
            number: number.to_string(),
            padstack: format!("PS_{number}"),
            x_mm,
            y_mm,
            rotation_deg,
            is_through: false,
            is_mechanical: false,
            pad_width_mm,
            pad_height_mm,
            pad_figure: pad_figure.to_string(),
            pad_valid: true,
            hole_type: "NONE".to_string(),
            drill_diameter_mm: 0.0,
            drill_width_mm: 0.0,
            drill_height_mm: 0.0,
            plating: "PLATED".to_string(),
            padstack_usage: "SMD".to_string(),
        }
    }

    fn make_group(
        footprint: &str,
        rep_rot: f64,
        rep_mirrored: bool,
        pins: Vec<SkillPin>,
    ) -> FcFootprintGroup {
        let skill_group = SkillGroup {
            footprint_name: footprint.to_string(),
            symbol_name: footprint.to_string(),
            representative_x_mm: 0.0,
            representative_y_mm: 0.0,
            representative_rotation_deg: rep_rot,
            representative_mirrored: rep_mirrored,
            instances: vec![FcInstance {
                refdes: "U1".to_string(),
                layer: if rep_mirrored { "BOTTOM" } else { "TOP" }.to_string(),
                x_mm: 0.0,
                y_mm: 0.0,
                rotation_deg: rep_rot,
                mirrored: rep_mirrored,
                texts: Vec::new(),
            }],
            pins,
            package_geometry: Vec::new(),
            model3d: FcModel3d::default(),
        };
        build_group_from_skill(&skill_group)
    }

    fn measure<'a>(group: &'a FcFootprintGroup, key: &str) -> &'a FcMeasureValue {
        group
            .measurements
            .iter()
            .find(|item| item.key == key)
            .unwrap_or_else(|| panic!("missing measurement {key}"))
    }

    fn qfn_group() -> FcFootprintGroup {
        let mut pins: Vec<SkillPin> = Vec::new();
        let mut number = 1usize;
        for y in [-0.75, -0.25, 0.25, 0.75] {
            pins.push(skill_pin(
                &number.to_string(),
                -2.5,
                y,
                0.0,
                0.25,
                0.7,
                "OBLONG_Y",
            ));
            number += 1;
        }
        for y in [-0.75, -0.25, 0.25, 0.75] {
            pins.push(skill_pin(
                &number.to_string(),
                2.5,
                y,
                180.0,
                0.25,
                0.7,
                "OBLONG_Y",
            ));
            number += 1;
        }
        for x in [-0.75, -0.25, 0.25, 0.75] {
            pins.push(skill_pin(
                &number.to_string(),
                x,
                2.5,
                90.0,
                0.25,
                0.7,
                "OBLONG_Y",
            ));
            number += 1;
        }
        for x in [-0.75, -0.25, 0.25, 0.75] {
            pins.push(skill_pin(
                &number.to_string(),
                x,
                -2.5,
                270.0,
                0.25,
                0.7,
                "OBLONG_Y",
            ));
            number += 1;
        }
        pins.push(skill_pin("33", 0.0, 0.0, 0.0, 3.2, 3.2, "SQUARE"));
        make_group("QFN16_TEST", 0.0, false, pins)
    }

    fn chip0402_group() -> FcFootprintGroup {
        make_group(
            "R0402_TEST",
            0.0,
            false,
            vec![
                skill_pin("1", -0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
                skill_pin("2", 0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
            ],
        )
    }

    fn template_for(footprint: &str) -> FcTemplate {
        FcTemplate {
            schema_version: FC_TEMPLATE_SCHEMA_VERSION,
            id: String::new(),
            name: "Test spec".to_string(),
            footprint_name: footprint.to_string(),
            description: String::new(),
            mount_type: String::new(),
            pin_count_expected: None,
            exposed_pin_numbers: Vec::new(),
            unit: "mm".to_string(),
            parameters: Vec::new(),
            reference_images: Vec::new(),
            created_at: 0,
            updated_at: 0,
            ..FcTemplate::default()
        }
    }

    fn normalize_for_test(mut template: FcTemplate) -> FcTemplate {
        if template.id.is_empty() {
            template.id = "fcs_test".to_string();
        }
        normalize_validate_template(&mut template).unwrap();
        template
    }

    fn comparison<'a>(result: &'a FcGroupResult, key: &str) -> &'a FcComparison {
        result
            .comparisons
            .iter()
            .find(|item| item.key == key)
            .unwrap_or_else(|| panic!("missing comparison {key}"))
    }

    fn snapshot_from_groups(groups: Vec<FcFootprintGroup>) -> FcBoardSnapshot {
        let component_count: usize = groups.iter().map(|group| group.instance_count).sum();
        FcBoardSnapshot {
            schema_version: FC_TEMPLATE_SCHEMA_VERSION,
            snapshot_id: "snap-test-1".to_string(),
            captured_at: 1_766_200_000_000,
            app_version: "0.0.0-test".to_string(),
            design_name: "DEMO_BOARD".to_string(),
            design_path: "C:/work/demo/DEMO_BOARD.brd".to_string(),
            units: "mils".to_string(),
            accuracy: 2,
            read_only: false,
            design_modified: true,
            allegro_version: "17.4".to_string(),
            component_count,
            unique_group_count: groups.len(),
            warnings: Vec::new(),
            groups,
        }
    }

    #[test]
    fn qfn_measurements_normalize_pitch_and_exclude_cross_package_gaps() {
        let group = qfn_group();
        assert_eq!(group.pin_count, 17);
        assert_eq!(group.mechanical_pin_count, 0);
        assert_eq!(group.mount_type, "SMD");
        assert_eq!(group.symbol_type, "package");
        assert_eq!(group.layer_counts, FcLayerCounts { top: 1, bottom: 0 });

        let pin_count = measure(&group, "pinCount");
        assert!(pin_count.available);
        assert!(!pin_count.uncertain);
        assert_eq!(pin_count.min, Some(17.0));

        let pad_width = measure(&group, "padWidth");
        assert!(!pad_width.uncertain);
        assert!((pad_width.min.unwrap() - 0.25).abs() < 1e-6);
        assert!((pad_width.max.unwrap() - 0.25).abs() < 1e-6);
        assert_eq!(pad_width.extreme_min_label, "1");
        assert_ne!(pad_width.extreme_max_label, "33");

        let pad_height = measure(&group, "padHeight");
        assert!((pad_height.min.unwrap() - 0.7).abs() < 1e-6);
        assert!((pad_height.max.unwrap() - 0.7).abs() < 1e-6);

        let exposed_pin = group
            .pins
            .iter()
            .find(|pin| pin.number == "33")
            .expect("EP pin");
        assert_eq!(exposed_pin.pad_class, FC_PAD_CLASS_EXPOSED);
        assert_eq!(
            group
                .pins
                .iter()
                .filter(|pin| pin.pad_class == FC_PAD_CLASS_EXPOSED)
                .count(),
            1
        );
        let exposed_width = measure(&group, "exposedPadWidth");
        assert!(exposed_width.available);
        assert!((exposed_width.min.unwrap() - 3.2).abs() < 1e-6);
        assert!((exposed_width.max.unwrap() - 3.2).abs() < 1e-6);
        assert_eq!(exposed_width.extreme_max_label, "33");
        let exposed_height = measure(&group, "exposedPadHeight");
        assert!((exposed_height.min.unwrap() - 3.2).abs() < 1e-6);
        assert_eq!(
            measure(&group, "exposedPadShape").value_text,
            "square"
        );

        let pitch = measure(&group, "pitch");
        assert!(pitch.available);
        assert!((pitch.min.unwrap() - 0.5).abs() < 1e-6);
        assert!((pitch.max.unwrap() - 0.5).abs() < 1e-6);
        assert!((pitch.median.unwrap() - 0.5).abs() < 1e-6);
        assert!((pitch.dominant.unwrap() - 0.5).abs() < 1e-6);

        let row_span = measure(&group, "rowSpan");
        assert!((row_span.min.unwrap() - 5.0).abs() < 1e-6);
        let col_span = measure(&group, "colSpan");
        assert!((col_span.min.unwrap() - 5.0).abs() < 1e-6);
        let overall_x = measure(&group, "overallSpanX");
        assert!((overall_x.min.unwrap() - 5.0).abs() < 1e-6);
        let overall_y = measure(&group, "overallSpanY");
        assert!((overall_y.min.unwrap() - 5.0).abs() < 1e-6);

        let shape = measure(&group, "padShape");
        assert!(shape.available);
        assert!(!shape.uncertain);
        assert_eq!(shape.value_text, "oblong");

        let hole = measure(&group, "holeDiameter");
        assert!(!hole.available);
        assert_eq!(hole.reason_code, "no_through_holes");
    }

    #[test]
    fn exposed_pad_override_reclassifies_offcenter_pads_and_keeps_min_max() {
        let group = make_group(
            "OFFCENTER_EP",
            0.0,
            false,
            vec![
                skill_pin("1", -1.0, -1.0, 0.0, 0.3, 0.6, "RECTANGLE"),
                skill_pin("2", 1.0, -1.0, 0.0, 0.3, 0.6, "RECTANGLE"),
                skill_pin("3", -1.0, 1.0, 0.0, 0.3, 0.6, "RECTANGLE"),
                skill_pin("4", 1.0, 1.0, 0.0, 0.3, 0.6, "RECTANGLE"),
                skill_pin("5", 0.9, 0.9, 0.0, 2.0, 2.0, "SQUARE"),
            ],
        );
        assert!(group
            .pins
            .iter()
            .all(|pin| pin.pad_class == FC_PAD_CLASS_PERIPHERAL));
        assert!((measure(&group, "padWidth").max.unwrap() - 2.0).abs() < 1e-6);

        let mut template = template_for("OFFCENTER_EP");
        template.exposed_pin_numbers = vec![" 5 ".to_string(), "5".to_string()];
        template.parameters = vec![
            numeric_parameter(
                "padWidth",
                "Peripheral pad width",
                Some(0.3),
                Some(0.05),
                None,
                None,
            ),
            numeric_parameter(
                "exposedPadWidth",
                "Exposed pad width",
                Some(2.0),
                Some(0.05),
                None,
                None,
            ),
            shape_parameter_with_key("exposedPadShape", "square"),
        ];
        let template = normalize_for_test(template);
        assert_eq!(template.exposed_pin_numbers, vec!["5".to_string()]);
        let result = evaluate_group(&group, Some(&template), None, None, None, None).unwrap();
        let peripheral = comparison(&result, "padWidth");
        assert_eq!(peripheral.status, "pass");
        assert_eq!(peripheral.measured_display, "0.30 mm");
        let exposed = comparison(&result, "exposedPadWidth");
        assert_eq!(exposed.status, "pass");
        assert_eq!(exposed.measured_display, "2.00 mm");
        assert_eq!(comparison(&result, "exposedPadShape").status, "pass");
        assert_eq!(result.status, "pass");
        let effective_exposed = result
            .pads
            .iter()
            .find(|pin| pin.number == "5")
            .expect("overridden exposed pin");
        assert_eq!(effective_exposed.pad_class, FC_PAD_CLASS_EXPOSED);
    }

    #[test]
    fn template_rejects_invalid_exposed_pin_override_entries() {
        let mut long_pin = template_for("FP_LONG_EP");
        long_pin.id = "fcs_test".to_string();
        long_pin.exposed_pin_numbers = vec!["X".repeat(FC_MAX_EXPOSED_PIN_CHARS + 1)];
        assert_eq!(
            normalize_validate_template(&mut long_pin).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );

        let mut too_many = template_for("FP_MANY_EP");
        too_many.id = "fcs_test".to_string();
        too_many.exposed_pin_numbers = (0..=FC_MAX_EXPOSED_PIN_ENTRIES)
            .map(|index| format!("P{index}"))
            .collect();
        assert_eq!(
            normalize_validate_template(&mut too_many).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );
    }

    #[test]
    fn markdown_report_warns_when_exposed_pad_is_detected_but_not_configured() {
        let workspace = TempWorkspace::new("ep_warning");
        let dir = workspace.dir();
        let snapshot = snapshot_from_groups(vec![qfn_group()]);
        let mut template = template_for("QFN16_TEST");
        template.name = "QFN peripheral only".to_string();
        template.parameters = vec![numeric_parameter(
            "padWidth",
            "Peripheral pad width",
            Some(0.25),
            Some(0.05),
            None,
            None,
        )];
        let saved = save_template_in(dir, template, Vec::new()).unwrap();
        let mut bindings = HashMap::new();
        bindings.insert("QFN16_TEST".to_string(), saved.template.id.clone());
        let input = FcEvaluateInput {
            snapshot_id: snapshot.snapshot_id.clone(),
            bindings,
            manual_values: HashMap::new(),
            manual_distances: HashMap::new(),
            overlay_reviews: HashMap::new(),
            overrides: HashMap::new(),
        };
        let report = evaluate_report_for_snapshot(dir, &snapshot, &input).unwrap();
        let zh_markdown = render_markdown_report(&report, "zh-CN");
        assert!(zh_markdown.contains("外露焊盘提示"));
        assert!(zh_markdown.contains("检测到外露焊盘引脚 33"));
        let en_markdown = render_markdown_report(&report, "en-US");
        assert!(en_markdown.contains("Exposed pad notice"));
        assert!(en_markdown.contains("Exposed pad pin(s) detected (33)"));
    }

    #[test]
    fn chip_0402_measurements_cover_pitch_spans_and_unavailable_axis() {
        let group = chip0402_group();
        assert_eq!(group.pin_count, 2);
        assert_eq!(group.mount_type, "SMD");
        let pitch = measure(&group, "pitch");
        assert!((pitch.min.unwrap() - 1.0).abs() < 1e-6);
        assert!((pitch.dominant.unwrap() - 1.0).abs() < 1e-6);
        let row_span = measure(&group, "rowSpan");
        assert!((row_span.min.unwrap() - 1.0).abs() < 1e-6);
        let col_span = measure(&group, "colSpan");
        assert!(!col_span.available);
        assert_eq!(col_span.reason_code, "no_adjacent_pins");
        let overall_x = measure(&group, "overallSpanX");
        assert!((overall_x.min.unwrap() - 1.0).abs() < 1e-6);
        let overall_y = measure(&group, "overallSpanY");
        assert!((overall_y.min.unwrap() - 0.0).abs() < 1e-6);
        assert_eq!(measure(&group, "padShape").value_text, "rectangle");
        let pad = measure(&group, "padWidth");
        assert!((pad.min.unwrap() - 0.6).abs() < 1e-6);
        assert!((pad.max.unwrap() - 0.6).abs() < 1e-6);
        assert!(group
            .pins
            .iter()
            .all(|pin| pin.pad_class == FC_PAD_CLASS_PERIPHERAL));
        let exposed = measure(&group, "exposedPadWidth");
        assert!(!exposed.available);
        assert_eq!(exposed.reason_code, "no_exposed_pads");
    }

    #[test]
    fn rotated_and_mirrored_groups_normalize_geometry_and_keep_intrinsic_pad_dimensions() {
        let rep_x = 10.0;
        let rep_y = 20.0;
        let local_points = [(0.0, 0.0), (1.0, 0.0), (0.5, 0.2)];
        let radians = 90.0f64.to_radians();
        let (sin_v, cos_v) = (radians.sin(), radians.cos());
        let mut pins: Vec<SkillPin> = Vec::new();
        for (index, (lx, ly)) in local_points.iter().enumerate() {
            let wx = rep_x + lx * cos_v - ly * sin_v;
            let wy = rep_y + lx * sin_v + ly * cos_v;
            let mut pin = skill_pin(
                &(index + 1).to_string(),
                wx,
                wy,
                90.0 + (index as f64) * 90.0,
                0.6,
                0.3,
                "RECTANGLE",
            );
            if index == 0 {
                pin.pad_valid = true;
            }
            pins.push(pin);
        }
        let skill_group = SkillGroup {
            footprint_name: "ROTATED_FP".to_string(),
            symbol_name: "ROTATED_FP".to_string(),
            representative_x_mm: rep_x,
            representative_y_mm: rep_y,
            representative_rotation_deg: 90.0,
            representative_mirrored: false,
            instances: vec![FcInstance {
                refdes: "U9".to_string(),
                layer: "TOP".to_string(),
                x_mm: rep_x,
                y_mm: rep_y,
                rotation_deg: 90.0,
                mirrored: false,
                texts: Vec::new(),
            }],
            pins,
            package_geometry: Vec::new(),
            model3d: FcModel3d::default(),
        };
        let group = build_group_from_skill(&skill_group);
        assert_eq!(group.representative.refdes, "U9");
        assert_eq!(group.layer_counts, FcLayerCounts { top: 1, bottom: 0 });
        let overall_x = measure(&group, "overallSpanX");
        let overall_y = measure(&group, "overallSpanY");
        assert!((overall_x.min.unwrap() - 1.0).abs() < 1e-5);
        assert!((overall_y.min.unwrap() - 0.2).abs() < 1e-5);
        let local0 = &group.pins[0];
        assert!(local0.local_x_mm.abs() < 1e-5);
        assert!(local0.local_y_mm.abs() < 1e-5);
        assert!(local0.local_rotation_deg.abs() < 1e-5);
        let local1 = &group.pins[1];
        assert!((local1.local_x_mm - 1.0).abs() < 1e-5);
        assert!(local1.local_y_mm.abs() < 1e-5);
        assert!((local1.local_rotation_deg - 90.0).abs() < 1e-5);
        let pad_width = measure(&group, "padWidth");
        assert!((pad_width.min.unwrap() - 0.6).abs() < 1e-5);
        assert!((pad_width.max.unwrap() - 0.6).abs() < 1e-5);
        let pad_height = measure(&group, "padHeight");
        assert!((pad_height.min.unwrap() - 0.3).abs() < 1e-5);

        let mirrored = make_group(
            "MIRRORED_FP",
            0.0,
            true,
            vec![
                skill_pin("1", -1.0, 0.0, 180.0, 0.8, 0.4, "RECTANGLE"),
                skill_pin("2", 1.0, 0.0, 180.0, 0.8, 0.4, "RECTANGLE"),
            ],
        );
        assert_eq!(mirrored.layer_counts, FcLayerCounts { top: 0, bottom: 1 });
        assert_eq!(mirrored.layers, vec!["BOTTOM".to_string()]);
        assert!(mirrored.representative.mirrored);
        assert_eq!(mirrored.pins[0].local_rotation_deg, 180.0);
        let mirrored_overall_x = measure(&mirrored, "overallSpanX");
        assert!((mirrored_overall_x.min.unwrap() - 2.0).abs() < 1e-5);
        let mirrored_pad_w = measure(&mirrored, "padWidth");
        assert!((mirrored_pad_w.min.unwrap() - 0.8).abs() < 1e-5);
    }

    #[test]
    fn through_hole_slots_mechanical_pins_and_non_package_symbols_are_classified() {
        let mut slot_a = skill_pin("1", -1.0, 0.0, 0.0, 1.0, 2.1, "OBLONG_Y");
        slot_a.is_through = true;
        slot_a.hole_type = "OVAL SLOT".to_string();
        slot_a.drill_diameter_mm = 0.6;
        slot_a.drill_width_mm = 0.6;
        slot_a.drill_height_mm = 1.7;
        slot_a.padstack_usage = "SLOT".to_string();
        let mut slot_b = slot_a.clone();
        slot_b.number = "2".to_string();
        slot_b.x_mm = 1.0;
        let mut mechanical_hole = skill_pin("", 0.0, 2.0, 0.0, 0.65, 0.65, "CIRCLE");
        mechanical_hole.is_through = true;
        mechanical_hole.is_mechanical = true;
        mechanical_hole.hole_type = "CIRCLE_DRILL".to_string();
        mechanical_hole.drill_diameter_mm = 0.65;
        mechanical_hole.plating = "NON_PLATED".to_string();
        mechanical_hole.padstack_usage = "MECHANICAL_HOLE".to_string();
        let connector = make_group(
            "CONN_PTH",
            0.0,
            false,
            vec![slot_a, slot_b.clone(), mechanical_hole],
        );
        assert_eq!(connector.symbol_type, "package");
        assert_eq!(connector.mount_type, "PTH");
        assert_eq!(connector.pin_count, 2);
        assert_eq!(connector.mechanical_pin_count, 0);
        assert_eq!(connector.locating_hole_count, 1);
        assert_eq!(connector.total_pin_count, 3);
        let pin_count = measure(&connector, "pinCount");
        assert!(!pin_count.uncertain);
        let hole = measure(&connector, "holeDiameter");
        assert!(hole.available);
        assert!(!hole.uncertain);
        assert!((hole.min.unwrap() - 0.6).abs() < 1e-6);
        assert!((hole.max.unwrap() - 0.6).abs() < 1e-6);
        assert_eq!(hole.extreme_min_label, "1");
        assert_eq!(hole.extreme_max_label, "2");
        assert_eq!(hole.notes.len(), 1);
        assert_eq!(hole.notes[0].code, "slot_hole");
        assert!(hole.notes[0].detail.contains("0.60 x 1.70"));
        assert!(hole.notes[0].detail.contains("x2"));

        let mut smd_pin = skill_pin("3", 0.0, -1.0, 0.0, 0.4, 0.8, "RECTANGLE");
        smd_pin.padstack = "SMD_PAD".to_string();
        let mixed = make_group("CONN_MIX", 0.0, false, vec![slot_b.clone(), smd_pin]);
        assert_eq!(mixed.mount_type, "MIX");

        let mechanical_only = make_group(
            "MOUNT_HOLE",
            0.0,
            false,
            vec![{
                let mut pin = skill_pin("", 0.0, 0.0, 0.0, 0.65, 0.65, "CIRCLE");
                pin.is_through = true;
                pin.is_mechanical = true;
                pin.drill_diameter_mm = 0.65;
                pin
            }],
        );
        assert_eq!(mechanical_only.symbol_type, "mechanical");
        assert_eq!(mechanical_only.mount_type, "PTH");
        assert_eq!(mechanical_only.pin_count, 0);
        assert_eq!(mechanical_only.mechanical_pin_count, 1);
        assert!(!measure(&mechanical_only, "padWidth").available);
        let mech_mount = measure(&mechanical_only, "mountType");
        assert!(mech_mount.available);
        assert!(mech_mount.uncertain);
        assert_eq!(mech_mount.value_text, "PTH");

        let no_pin = make_group("FIDUCIAL_MARK", 0.0, false, Vec::new());
        assert_eq!(no_pin.symbol_type, "no_pin");
        assert_eq!(no_pin.mount_type, "UNKNOWN");
        assert_eq!(no_pin.pin_count, 0);
        assert_eq!(measure(&no_pin, "pinCount").min, Some(0.0));
        let no_pin_mount = measure(&no_pin, "mountType");
        assert!(!no_pin_mount.available);
        assert_eq!(no_pin_mount.reason_code, "no_pins");
    }

    #[test]
    fn duplicate_unnamed_and_custom_shapes_are_flagged_for_review() {
        let duplicate = make_group(
            "DUP_FP",
            0.0,
            false,
            vec![
                skill_pin("1", -0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
                skill_pin("1", 0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
            ],
        );
        let pin_count = measure(&duplicate, "pinCount");
        assert!(pin_count.uncertain);
        assert_eq!(pin_count.reason_code, "duplicate_pin_numbers");
        assert_eq!(pin_count.reason_detail, "1");
        assert!(duplicate
            .diagnostics
            .iter()
            .any(|issue| issue.code == "duplicate_pin_numbers"));

        let unnamed = make_group(
            "UNNAMED_FP",
            0.0,
            false,
            vec![
                skill_pin("", -0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
                skill_pin("1", 0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
            ],
        );
        let unnamed_count = measure(&unnamed, "pinCount");
        assert!(unnamed_count.uncertain);
        assert_eq!(unnamed_count.reason_code, "unnamed_pin_numbers");
        assert_eq!(unnamed_count.reason_detail, "1");

        let custom_shape = make_group(
            "CUSTOM_SHAPE_FP",
            0.0,
            false,
            vec![
                skill_pin("1", -1.0, 0.0, 0.0, 0.4, 0.3, "SHAPE"),
                skill_pin("2", 1.0, 0.0, 0.0, 0.4, 0.3, "SHAPE"),
            ],
        );
        let shape = measure(&custom_shape, "padShape");
        assert!(shape.available);
        assert!(shape.uncertain);
        assert_eq!(shape.reason_code, "custom_pad_shape");
        assert_eq!(shape.value_text, "custom");
    }

    #[test]
    fn numeric_comparisons_handle_tolerance_range_boundary_and_failures() {
        let group = chip0402_group();
        let mut template = template_for("R0402_TEST");
        template.pin_count_expected = Some(2);
        template.mount_type = "SMD".to_string();
        template.parameters = vec![
            numeric_parameter("padWidth", "Pad width", Some(0.6), Some(0.05), None, None),
            numeric_parameter("padHeight", "Pad height", None, None, Some(0.5), Some(0.7)),
            numeric_parameter("pitch", "Pitch", Some(1.0), Some(0.05), None, None),
            numeric_parameter("rowSpan", "Row span", Some(1.0), Some(0.05), None, None),
            numeric_parameter(
                "overallSpanX",
                "Overall span X",
                Some(1.0),
                Some(0.05),
                None,
                None,
            ),
            numeric_parameter(
                "overallSpanY",
                "Overall span Y",
                Some(0.0),
                Some(0.05),
                None,
                None,
            ),
            shape_parameter("rectangle"),
            numeric_parameter("colSpan", "Column span", Some(1.0), Some(0.05), None, None),
            numeric_parameter(
                "padWidth",
                "Duplicate key",
                None,
                None,
                None,
                None,
            ),
        ];
        template.id = "fcs_test".to_string();
        let error = normalize_validate_template(&mut template).unwrap_err();
        assert_eq!(error.code, "FC_TEMPLATE_INVALID");
        template.parameters.pop();
        template.parameters.iter_mut().for_each(|parameter| {
            if parameter.key == "padWidth" {
                parameter.label = "Pad width".to_string();
            }
        });
        let template = normalize_for_test(template);
        let result = evaluate_group(&group, Some(&template), None, None, None, None).unwrap();
        let width = comparison(&result, "padWidth");
        assert_eq!(width.status, "pass");
        assert_eq!(width.measured_display, "0.60 mm");
        assert_eq!(comparison(&result, "padHeight").status, "pass");
        assert_eq!(comparison(&result, "pitch").status, "pass");
        assert_eq!(comparison(&result, "rowSpan").status, "pass");
        assert_eq!(comparison(&result, "overallSpanX").status, "pass");
        assert_eq!(comparison(&result, "overallSpanY").status, "pass");
        assert_eq!(comparison(&result, "padShape").status, "pass");
        let col_span = comparison(&result, "colSpan");
        assert_eq!(col_span.status, "unable");
        assert_eq!(col_span.reason_code, "no_adjacent_pins");
        assert_eq!(result.status, "unable");
        assert_eq!(result.auto_status, "unable");

        let mut failing_template = template_for("R0402_TEST");
        failing_template.parameters = vec![numeric_parameter(
            "padWidth",
            "Pad width",
            Some(0.68),
            Some(0.05),
            None,
            None,
        )];
        let failing_template = normalize_for_test(failing_template);
        let failing = evaluate_group(&group, Some(&failing_template), None, None, None, None).unwrap();
        let width = comparison(&failing, "padWidth");
        assert_eq!(width.status, "fail");
        assert_eq!(width.reason_code, "out_of_tolerance");
        assert_eq!(width.delta, Some(-0.08));
        assert_eq!(width.over_limit, Some(0.03));
        assert!(!width.worst_label.is_empty());

        let mut boundary_template = template_for("R0402_TEST");
        boundary_template.parameters = vec![numeric_parameter(
            "padWidth",
            "Pad width",
            Some(0.65),
            Some(0.05),
            None,
            None,
        )];
        let boundary_template = normalize_for_test(boundary_template);
        let boundary = evaluate_group(&group, Some(&boundary_template), None, None, None, None).unwrap();
        let width = comparison(&boundary, "padWidth");
        assert_eq!(width.status, "review");
        assert_eq!(width.reason_code, "boundary_value");

        let mut range_fail_template = template_for("R0402_TEST");
        range_fail_template.parameters = vec![numeric_parameter(
            "padWidth",
            "Pad width",
            None,
            None,
            Some(0.61),
            Some(0.7),
        )];
        let range_fail_template = normalize_for_test(range_fail_template);
        let range_fail = evaluate_group(&group, Some(&range_fail_template), None, None, None, None).unwrap();
        let width = comparison(&range_fail, "padWidth");
        assert_eq!(width.status, "fail");
        assert_eq!(width.over_limit, Some(0.01));

        let mut range_boundary_template = template_for("R0402_TEST");
        range_boundary_template.parameters = vec![numeric_parameter(
            "padWidth",
            "Pad width",
            None,
            None,
            Some(0.6),
            Some(0.7),
        )];
        let range_boundary_template = normalize_for_test(range_boundary_template);
        let range_boundary =
            evaluate_group(&group, Some(&range_boundary_template), None, None, None, None).unwrap();
        assert_eq!(comparison(&range_boundary, "padWidth").status, "review");
    }

    #[test]
    fn not_checked_disabled_custom_manual_and_override_rules_work() {
        let group = chip0402_group();
        let mut template = template_for("R0402_TEST");
        template.parameters = vec![
            numeric_parameter("padWidth", "Pad width", Some(0.6), Some(0.05), None, None),
            {
                let mut disabled = numeric_parameter(
                    "padHeight",
                    "Pad height",
                    Some(9.0),
                    Some(0.05),
                    None,
                    None,
                );
                disabled.enabled = false;
                disabled
            },
            numeric_parameter("pitch", "Pitch", None, None, None, None),
            numeric_parameter("custom_gap", "Gap", Some(2.0), Some(0.05), None, None),
        ];
        let template = normalize_for_test(template);
        let result = evaluate_group(&group, Some(&template), None, None, None, None).unwrap();
        assert_eq!(comparison(&result, "padWidth").status, "pass");
        assert!(result.comparisons.iter().all(|item| item.key != "padHeight"));
        let pitch = comparison(&result, "pitch");
        assert_eq!(pitch.status, "not_checked");
        assert_eq!(pitch.reason_code, "not_configured");
        assert_eq!(pitch.measured_display, "1.00 mm");
        let custom = comparison(&result, "custom_gap");
        assert_eq!(custom.status, "unable");
        assert_eq!(custom.reason_code, "missing_manual_value");
        assert_eq!(custom.source, "manual");
        assert_eq!(result.status, "unable");

        let mut manual_values = HashMap::new();
        manual_values.insert("custom_gap".to_string(), 2.02);
        let manual_result =
            evaluate_group(&group, Some(&template), Some(&manual_values), None, None, None).unwrap();
        let custom = comparison(&manual_result, "custom_gap");
        assert_eq!(custom.status, "pass");
        assert_eq!(custom.measured_min, Some(2.02));
        assert_eq!(custom.measured_display, "2.02 mm");

        let mut override_map = HashMap::new();
        override_map.insert(
            "custom_gap".to_string(),
            FcOverrideInput {
                status: "fail".to_string(),
                reason: "datasheet shows different value".to_string(),
            },
        );
        let overridden = evaluate_group(
            &group,
            Some(&template),
            Some(&manual_values),
            None,
            None,
            Some(&override_map),
        )
        .unwrap();
        let custom = comparison(&overridden, "custom_gap");
        assert_eq!(custom.auto_status, "pass");
        assert_eq!(custom.status, "fail");
        let applied = custom.overridden.as_ref().unwrap();
        assert_eq!(applied.status, "fail");
        assert_eq!(applied.reason, "datasheet shows different value");
        assert_eq!(comparison(&overridden, "pitch").status, "not_checked");
        assert_eq!(overridden.status, "fail");

        let mut bad_override = HashMap::new();
        bad_override.insert(
            "padWidth".to_string(),
            FcOverrideInput {
                status: "maybe".to_string(),
                reason: "".to_string(),
            },
        );
        let error = evaluate_group(
            &group,
            Some(&template),
            None,
            None,
            None,
            Some(&bad_override),
        )
        .unwrap_err();
        assert_eq!(error.code, "FC_OVERRIDE_INVALID");
    }

    #[test]
    fn mil_comparison_converts_units_and_rounds_to_display_precision() {
        let group = chip0402_group();
        let mut template = template_for("R0402_TEST");
        template.unit = "mil".to_string();
        template.parameters = vec![
            numeric_parameter("padWidth", "Pad width", Some(23.6), Some(1.0), None, None),
            numeric_parameter("padHeight", "Pad height", Some(24.6), Some(1.0), None, None),
        ];
        let template = normalize_for_test(template);
        let result = evaluate_group(&group, Some(&template), None, None, None, None).unwrap();
        let width = comparison(&result, "padWidth");
        assert_eq!(width.status, "pass");
        assert_eq!(width.measured_min, Some(23.6));
        assert_eq!(width.measured_display, "23.6 mil");
        assert_eq!(width.expected_display, "23.6 ± 1.0 mil");
        let height = comparison(&result, "padHeight");
        assert_eq!(height.status, "review");
        assert_eq!(height.reason_code, "boundary_value");
        assert_eq!(height.unit, "mil");
    }

    #[test]
    fn enum_and_count_comparisons_cover_pin_count_mount_and_shape() {
        let qfn = qfn_group();
        let mut template = template_for("QFN16_TEST");
        template.pin_count_expected = Some(17);
        template.mount_type = "SMD".to_string();
        template.parameters = vec![
            shape_parameter("oblong"),
            shape_parameter_with_key("exposedPadShape", "square"),
        ];
        let template = normalize_for_test(template);
        let result = evaluate_group(&qfn, Some(&template), None, None, None, None).unwrap();
        assert_eq!(comparison(&result, "pinCount").status, "pass");
        assert_eq!(comparison(&result, "mountType").status, "pass");
        assert_eq!(comparison(&result, "padShape").status, "pass");
        assert_eq!(comparison(&result, "exposedPadShape").status, "pass");
        assert_eq!(result.status, "pass");

        let mut mismatch = template_for("QFN16_TEST");
        mismatch.pin_count_expected = Some(16);
        mismatch.mount_type = "PTH".to_string();
        mismatch.parameters = vec![shape_parameter("rectangle")];
        let mismatch = normalize_for_test(mismatch);
        let failed = evaluate_group(&qfn, Some(&mismatch), None, None, None, None).unwrap();
        let count = comparison(&failed, "pinCount");
        assert_eq!(count.status, "fail");
        assert_eq!(count.reason_code, "count_mismatch");
        assert_eq!(count.delta, Some(1.0));
        assert_eq!(count.over_limit, Some(1.0));
        let mount = comparison(&failed, "mountType");
        assert_eq!(mount.status, "fail");
        assert_eq!(mount.reason_code, "mount_mismatch");
        let shape = comparison(&failed, "padShape");
        assert_eq!(shape.status, "fail");
        assert_eq!(shape.reason_code, "shape_mismatch");

        let duplicate = make_group(
            "DUP_FP",
            0.0,
            false,
            vec![
                skill_pin("1", -0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
                skill_pin("1", 0.5, 0.0, 0.0, 0.6, 0.6, "RECTANGLE"),
            ],
        );
        let mut dup_template = template_for("DUP_FP");
        dup_template.pin_count_expected = Some(2);
        let dup_template = normalize_for_test(dup_template);
        let dup_result = evaluate_group(&duplicate, Some(&dup_template), None, None, None, None).unwrap();
        let count = comparison(&dup_result, "pinCount");
        assert_eq!(count.status, "review");
        assert_eq!(count.reason_code, "duplicate_pin_numbers");
        assert_eq!(count.reason_detail, "1");

        let mut custom_group = make_group(
            "CUSTOM_FP",
            0.0,
            false,
            vec![
                skill_pin("1", -0.5, 0.0, 0.0, 0.4, 0.3, "SHAPE"),
                skill_pin("2", 0.5, 0.0, 0.0, 0.4, 0.3, "SHAPE"),
            ],
        );
        custom_group.footprint_name = "CUSTOM_FP".to_string();
        let mut shape_template = template_for("CUSTOM_FP");
        shape_template.parameters = vec![shape_parameter("custom")];
        let shape_template = normalize_for_test(shape_template);
        let shape_result = evaluate_group(&custom_group, Some(&shape_template), None, None, None, None).unwrap();
        let shape = comparison(&shape_result, "padShape");
        assert_eq!(shape.status, "review");
        assert_eq!(shape.reason_code, "custom_pad_shape");
    }

    #[test]
    fn aggregate_status_priority_matches_requirements() {
        assert_eq!(aggregate_status(Vec::<String>::new()), "not_checked");
        assert_eq!(aggregate_status(["pass".to_string()]), "pass");
        assert_eq!(
            aggregate_status(["pass".to_string(), "not_checked".to_string()]),
            "not_checked"
        );
        assert_eq!(
            aggregate_status(["not_checked".to_string(), "unable".to_string()]),
            "unable"
        );
        assert_eq!(
            aggregate_status(["unable".to_string(), "review".to_string()]),
            "review"
        );
        assert_eq!(
            aggregate_status(["review".to_string(), "fail".to_string()]),
            "fail"
        );
        assert_eq!(
            aggregate_status([
                "fail".to_string(),
                "review".to_string(),
                "unable".to_string(),
                "not_checked".to_string(),
                "pass".to_string(),
            ]),
            "fail"
        );
    }

    #[test]
    fn evaluate_report_combines_bindings_manual_inputs_and_counts() {
        let workspace = TempWorkspace::new("evaluate_report");
        let dir = workspace.dir();
        let mut chip_template = template_for("r0402_test");
        chip_template.name = "Chip 0402 spec".to_string();
        chip_template.pin_count_expected = Some(2);
        chip_template.mount_type = "SMD".to_string();
        chip_template.parameters = vec![
            numeric_parameter("padWidth", "Pad width", Some(0.6), Some(0.05), None, None),
            numeric_parameter("custom_gap", "Gap", Some(2.0), Some(0.05), None, None),
        ];
        let saved = save_template_in(dir, chip_template, Vec::new()).unwrap();

        let snapshot = snapshot_from_groups(vec![
            chip0402_group(),
            qfn_group(),
            make_group("MOUNT_HOLE", 0.0, false, Vec::new()),
        ]);
        let mut bindings = HashMap::new();
        bindings.insert("r0402_test".to_string(), saved.template.id.clone());
        let mut manual_values = HashMap::new();
        manual_values.insert("r0402_test".to_string(), {
            let mut map = HashMap::new();
            map.insert("custom_gap".to_string(), 2.01);
            map
        });
        let mut overlay_reviews = HashMap::new();
        overlay_reviews.insert(
            "R0402_TEST".to_string(),
            FcOverlayReview {
                status: "pass".to_string(),
                note: "Datasheet p.4 reviewed".to_string(),
            },
        );
        let mut manual_distances = HashMap::new();
        manual_distances.insert(
            "r0402_test".to_string(),
            vec![FcManualDistance {
                id: "md_1".to_string(),
                label: "Pad edge gap".to_string(),
                measured: Some(0.55),
                expected: Some(0.5),
                unit: "mm".to_string(),
                notes: "overlay".to_string(),
            }],
        );
        let input = FcEvaluateInput {
            snapshot_id: snapshot.snapshot_id.clone(),
            bindings,
            manual_values,
            manual_distances,
            overlay_reviews,
            overrides: HashMap::new(),
        };
        let report = evaluate_report_for_snapshot(dir, &snapshot, &input).unwrap();
        assert_eq!(report.snapshot_id, snapshot.snapshot_id);
        assert_eq!(report.design_name, "DEMO_BOARD");
        assert_eq!(report.bound_group_count, 1);
        assert_eq!(report.unbound_group_count, 2);
        assert_eq!(report.unique_group_count, 3);
        assert_eq!(report.status_counts.pass, 1);
        assert_eq!(report.status_counts.not_checked, 2);
        let chip = report
            .groups
            .iter()
            .find(|group| group.footprint_name == "R0402_TEST")
            .unwrap();
        assert!(chip.bound);
        assert_eq!(chip.status, "pass");
        assert_eq!(chip.spec_name, "Chip 0402 spec");
        assert_eq!(chip.overlay_review.as_ref().unwrap().status, "pass");
        assert_eq!(chip.manual_distances.len(), 1);
        assert!(!chip.pads.is_empty());
        let unbound = report
            .groups
            .iter()
            .find(|group| group.footprint_name == "QFN16_TEST")
            .unwrap();
        assert!(!unbound.bound);
        assert_eq!(unbound.status, "not_checked");
        assert!(unbound.comparisons.is_empty());
        assert_eq!(unbound.spec_id, "");

        let mut bad_input = input.clone();
        bad_input.snapshot_id = "other".to_string();
        assert_eq!(
            evaluate_report_for_snapshot(dir, &snapshot, &bad_input)
                .unwrap_err()
                .code,
            "FC_SNAPSHOT_MISMATCH"
        );
        let mut missing_template_binding = input.clone();
        missing_template_binding
            .bindings
            .insert("QFN16_TEST".to_string(), "fcs_missing".to_string());
        assert_eq!(
            evaluate_report_for_snapshot(dir, &snapshot, &missing_template_binding)
                .unwrap_err()
                .code,
            "FC_TEMPLATE_NOT_FOUND"
        );
        let mut bad_override_input = input.clone();
        bad_override_input.overrides.insert(
            "R0402_TEST".to_string(),
            {
                let mut map = HashMap::new();
                map.insert(
                    "padWidth".to_string(),
                    FcOverrideInput {
                        status: "pass".to_string(),
                        reason: " ".to_string(),
                    },
                );
                map
            },
        );
        assert_eq!(
            evaluate_report_for_snapshot(dir, &snapshot, &bad_override_input)
                .unwrap_err()
                .code,
            "FC_OVERRIDE_INVALID"
        );
    }

    #[test]
    fn markdown_and_json_report_export_are_complete_and_path_safe() {
        let workspace = TempWorkspace::new("report_export");
        let dir = workspace.dir();
        let board_dir = dir.join("board");
        fs::create_dir_all(&board_dir).unwrap();
        let board_path = board_dir.join("DEMO.brd");

        let mut chip_template = template_for("R0402_TEST");
        chip_template.name = "Chip Spec".to_string();
        chip_template.parameters = vec![
            numeric_parameter("padWidth", "Pad width", Some(0.68), Some(0.05), None, None),
        ];
        let saved = save_template_in(dir, chip_template, Vec::new()).unwrap();
        let snapshot = snapshot_from_groups(vec![chip0402_group()]);
        let mut bindings = HashMap::new();
        bindings.insert("R0402_TEST".to_string(), saved.template.id.clone());
        let mut overrides = HashMap::new();
        overrides.insert("R0402_TEST".to_string(), {
            let mut map = HashMap::new();
            map.insert(
                "padWidth".to_string(),
                FcOverrideInput {
                    status: "review".to_string(),
                    reason: "confirmed against ECG drawing".to_string(),
                },
            );
            map
        });
        let mut overlay_reviews = HashMap::new();
        overlay_reviews.insert(
            "R0402_TEST".to_string(),
            FcOverlayReview {
                status: "review".to_string(),
                note: "Need vendor confirmation".to_string(),
            },
        );
        let mut manual_distances = HashMap::new();
        manual_distances.insert(
            "R0402_TEST".to_string(),
            vec![FcManualDistance {
                id: "md_1".to_string(),
                label: "Pad edge gap".to_string(),
                measured: Some(0.55),
                expected: Some(0.5),
                unit: "mm".to_string(),
                notes: "overlay".to_string(),
            }],
        );
        let mut manual_values = HashMap::new();
        manual_values.insert("R0402_TEST".to_string(), HashMap::new());
        let input = FcEvaluateInput {
            snapshot_id: snapshot.snapshot_id.clone(),
            bindings,
            manual_values,
            manual_distances,
            overlay_reviews,
            overrides,
        };
        let mut report = evaluate_report_for_snapshot(dir, &snapshot, &input).unwrap();
        report.design_path = board_path.to_string_lossy().to_string();

        let zh_markdown = render_markdown_report(&report, "zh-CN");
        assert!(zh_markdown.contains("封装检查报告"));
        assert!(zh_markdown.contains("DEMO_BOARD"));
        assert!(zh_markdown.contains("R0402_TEST"));
        assert!(zh_markdown.contains("Chip Spec"));
        assert!(zh_markdown.contains("需复核"));
        assert!(zh_markdown.contains("Need vendor confirmation"));
        assert!(zh_markdown.contains("confirmed against ECG drawing"));
        assert!(zh_markdown.contains("自动判定"));
        assert!(zh_markdown.contains("Pad edge gap"));
        assert!(zh_markdown.contains("焊盘宽度"));
        let en_markdown = render_markdown_report(&report, "en-US");
        assert!(en_markdown.contains("Footprint Check Report"));
        assert!(en_markdown.contains("Auto:"));
        assert!(en_markdown.contains("Override:"));

        let exports_dir = dir.join("exports");
        let json_path = exports_dir.join("report.json");
        let json_result = export_report_to_path(
            &report,
            "json",
            &json_path.to_string_lossy(),
            "zh",
        )
        .unwrap();
        assert_eq!(json_result.output_path, json_path.to_string_lossy());
        let json_value: Value = serde_json::from_slice(&fs::read(&json_path).unwrap()).unwrap();
        assert_eq!(json_value["format"], FC_REPORT_FORMAT);
        assert_eq!(json_value["version"], 1);
        assert_eq!(json_value["report"]["designName"], "DEMO_BOARD");
        assert_eq!(
            json_value["report"]["groups"][0]["comparisons"][0]["autoStatus"],
            "fail"
        );
        assert_eq!(
            json_value["report"]["groups"][0]["comparisons"][0]["status"],
            "review"
        );

        let md_path = exports_dir.join("report.md");
        let md_result =
            export_report_to_path(&report, "markdown", &md_path.to_string_lossy(), "zh").unwrap();
        assert!(md_result.bytes_written > 100);
        let content = fs::read_to_string(&md_path).unwrap();
        assert!(content.contains("## 封装汇总"));

        let inside_board = board_dir.join("report.json");
        assert_eq!(
            export_report_to_path(&report, "json", &inside_board.to_string_lossy(), "zh")
                .unwrap_err()
                .code,
            "FC_EXPORT_BOARD_DIR"
        );
        assert_eq!(
            export_report_to_path(&report, "html", &json_path.to_string_lossy(), "zh")
                .unwrap_err()
                .code,
            "FC_EXPORT_FORMAT_UNSUPPORTED"
        );
        assert_eq!(
            export_report_to_path(&report, "json", "  ", "zh")
                .unwrap_err()
                .code,
            "FC_EXPORT_PATH_EMPTY"
        );
    }

    #[test]
    fn report_export_requires_authoritative_snapshot_and_absolute_board_path() {
        let workspace = TempWorkspace::new("report_guard");
        let board_dir = workspace.dir().join("board");
        fs::create_dir_all(&board_dir).unwrap();
        let board_path = board_dir.join("DEMO.brd");
        let mut snapshot = snapshot_from_groups(vec![]);
        snapshot.design_path = board_path.to_string_lossy().to_string();
        let state = FootprintCheckState::new();
        let mut report = FcEvaluationReport::default();
        report.snapshot_id = snapshot.snapshot_id.clone();
        report.design_path = "C:/elsewhere/FAKE.brd".to_string();

        assert_eq!(
            prepare_report_for_export(&state, report.clone())
                .unwrap_err()
                .code,
            "FC_SNAPSHOT_NOT_FOUND"
        );

        state.store_snapshot(snapshot.clone());
        let prepared = prepare_report_for_export(&state, report.clone()).unwrap();
        assert_eq!(prepared.snapshot_id, snapshot.snapshot_id);
        assert_eq!(prepared.design_path, snapshot.design_path);

        let outside = workspace.dir().join("report.json");
        export_report_to_path(&prepared, "json", &outside.to_string_lossy(), "en").unwrap();
        let inside_board = board_dir.join("report.json");
        assert_eq!(
            export_report_to_path(
                &prepared,
                "json",
                &inside_board.to_string_lossy(),
                "en"
            )
            .unwrap_err()
            .code,
            "FC_EXPORT_BOARD_DIR"
        );

        let mut empty_design = prepared.clone();
        empty_design.design_path = "  ".to_string();
        assert_eq!(
            export_report_to_path(
                &empty_design,
                "json",
                &outside.to_string_lossy(),
                "en"
            )
            .unwrap_err()
            .code,
            "FC_EXPORT_BOARD_DIR"
        );
        let mut relative_design = prepared.clone();
        relative_design.design_path = "relative/DEMO.brd".to_string();
        assert_eq!(
            export_report_to_path(
                &relative_design,
                "json",
                &outside.to_string_lossy(),
                "en"
            )
            .unwrap_err()
            .code,
            "FC_EXPORT_BOARD_DIR"
        );

        let mut missing_id = report;
        missing_id.snapshot_id = "  ".to_string();
        assert_eq!(
            prepare_report_for_export(&state, missing_id)
                .unwrap_err()
                .code,
            "FC_REPORT_INVALID"
        );
    }

    #[test]
    fn starting_read_keeps_cached_snapshot_available() {
        let state = FootprintCheckState::new();
        let snapshot = snapshot_from_groups(vec![chip0402_group()]);
        state.store_snapshot(snapshot.clone());
        let cancel_flag = state.begin_read();
        assert!(
            state.snapshot_by_id(&snapshot.snapshot_id).is_some(),
            "starting a read must not discard the cached snapshot"
        );
        state.request_cancel();
        assert!(cancel_flag.load(Ordering::SeqCst));
        assert!(
            state.snapshot_by_id(&snapshot.snapshot_id).is_some(),
            "cancelling a read must keep the previous snapshot cached"
        );
    }

    #[test]
    fn timestamp_formatting_and_skill_file_contracts() {
        assert_eq!(render_timestamp_utc(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(render_timestamp_utc(86_400_000), "1970-01-02 00:00:00 UTC");
        assert_eq!(render_timestamp_utc(1_700_000_000_000), "2023-11-14 22:13:20 UTC");

        let skill_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../Cadence/allegro/tools/footprint_check.il");
        let bytes = fs::read(&skill_path).unwrap();
        assert!(bytes.iter().all(|byte| byte.is_ascii()));
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("procedure( boomflow_FootprintCheck_ReadBoard(outPath)"));
        assert!(text.contains("outfile"));
        assert!(text.contains("errset"));
        assert!(text.contains("designPath == \"\" || !rexMatchp"));
        assert!(text.contains("boomflow_fc_package_geometry_json"));
        assert!(text.contains("boomflow_fc_instance_texts_json"));
        assert!(text.contains("packageGeometry"));
        assert!(text.contains("model3d_unavailable"));
        assert!(text.contains("axlDBGetAttachedText"));
        assert!(!text.contains("axlSaveDesign"));
        assert!(!text.contains("axlOpenDesign"));
        assert!(!text.contains("axlDBCreate"));
    }
    fn test_bbox(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> FcBBox {
        FcBBox {
            min_x_mm: min_x,
            min_y_mm: min_y,
            max_x_mm: max_x,
            max_y_mm: max_y,
        }
    }

    fn geom_line(x1: f64, y1: f64, x2: f64, y2: f64, width: f64) -> FcGeomSegment {
        FcGeomSegment {
            kind: "line".to_string(),
            x1_mm: x1,
            y1_mm: y1,
            x2_mm: x2,
            y2_mm: y2,
            width_mm: width,
            ..FcGeomSegment::default()
        }
    }

    fn geom_rect_segments(
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
        width: f64,
    ) -> Vec<FcGeomSegment> {
        vec![
            geom_line(min_x, min_y, max_x, min_y, width),
            geom_line(max_x, min_y, max_x, max_y, width),
            geom_line(max_x, max_y, min_x, max_y, width),
            geom_line(min_x, max_y, min_x, min_y, width),
        ]
    }

    fn geom_circle(cx: f64, cy: f64, radius: f64, width: f64) -> FcGeomSegment {
        FcGeomSegment {
            kind: "arc".to_string(),
            x1_mm: cx,
            y1_mm: cy + radius,
            x2_mm: cx,
            y2_mm: cy + radius,
            width_mm: width,
            is_circle: true,
            center_x_mm: Some(cx),
            center_y_mm: Some(cy),
            radius_mm: Some(radius),
        }
    }

    fn test_geom(
        id: &str,
        layer: &str,
        bbox: FcBBox,
        segments: Vec<FcGeomSegment>,
    ) -> FcGeometryObject {
        FcGeometryObject {
            id: id.to_string(),
            layer: layer.to_string(),
            side: "TOP".to_string(),
            object_kind: "path".to_string(),
            bbox,
            segment_count: segments.len(),
            segments,
            ..FcGeometryObject::default()
        }
    }

    fn test_text(
        layer: &str,
        text: &str,
        x_mm: f64,
        y_mm: f64,
        rotation_deg: f64,
        bbox: FcBBox,
    ) -> FcTextObject {
        FcTextObject {
            refdes: String::new(),
            layer: layer.to_string(),
            text: text.to_string(),
            x_mm,
            y_mm,
            rotation_deg,
            mirrored: false,
            bbox: Some(bbox),
            has_bbox: true,
            height_mm: 1.27,
            line_width_mm: 0.15,
            width_mm: 0.9,
            char_space_mm: 0.13,
            metrics_valid: true,
        }
    }

    fn v2_skill_group() -> SkillGroup {
        let mut pins = vec![
            skill_pin("1", -2.3, -2.1, 0.0, 0.3, 0.8, "RECTANGLE"),
            skill_pin("2", -2.3, 2.1, 0.0, 0.3, 0.8, "RECTANGLE"),
            skill_pin("3", 2.3, 2.1, 0.0, 0.3, 0.8, "RECTANGLE"),
            skill_pin("4", 2.3, -2.1, 0.0, 0.3, 0.8, "RECTANGLE"),
            skill_pin("33", 0.0, 0.0, 0.0, 2.0, 2.0, "SQUARE"),
        ];
        let mut hole = skill_pin("", 1.5, 1.5, 0.0, 0.65, 0.65, "CIRCLE");
        hole.is_through = true;
        hole.is_mechanical = true;
        hole.hole_type = "CIRCLE_DRILL".to_string();
        hole.drill_diameter_mm = 0.65;
        hole.plating = "NON_PLATED".to_string();
        hole.padstack_usage = "MECHANICAL_HOLE".to_string();
        pins.push(hole);
        let package_geometry = vec![
            test_geom(
                "geom_place",
                "PACKAGE GEOMETRY/PLACE_BOUND_TOP",
                test_bbox(-2.5, -2.5, 2.5, 2.5),
                geom_rect_segments(-2.5, -2.5, 2.5, 2.5, 0.0),
            ),
            test_geom(
                "geom_body",
                "PACKAGE GEOMETRY/ASSEMBLY_TOP",
                test_bbox(-2.5, -2.5, 2.5, 2.5),
                geom_rect_segments(-2.5, -2.5, 2.5, 2.5, 0.15),
            ),
            test_geom(
                "geom_asm_marker",
                "PACKAGE GEOMETRY/ASSEMBLY_TOP",
                test_bbox(-3.05, -1.85, -2.45, -1.25),
                vec![geom_circle(-2.75, -1.55, 0.2, 0.2)],
            ),
            test_geom(
                "geom_outline",
                "PACKAGE GEOMETRY/SILKSCREEN_TOP",
                test_bbox(-2.7, -2.7, 2.7, 2.7),
                geom_rect_segments(-2.7, -2.7, 2.7, 2.7, 0.15),
            ),
            test_geom(
                "geom_marker",
                "PACKAGE GEOMETRY/SILKSCREEN_TOP",
                test_bbox(-3.05, -1.85, -2.45, -1.25),
                vec![geom_circle(-2.75, -1.55, 0.2, 0.2)],
            ),
        ];
        let texts = vec![
            test_text(
                "REF DES/SILKSCREEN_TOP",
                "U1",
                0.0,
                2.0,
                0.0,
                test_bbox(-0.5, 1.8, 0.5, 2.2),
            ),
            test_text(
                "REF DES/ASSEMBLY_TOP",
                "U1",
                0.0,
                2.0,
                0.0,
                test_bbox(-0.5, 1.8, 0.5, 2.2),
            ),
        ];
        SkillGroup {
            footprint_name: "V2_TEST".to_string(),
            symbol_name: "V2_TEST".to_string(),
            representative_x_mm: 0.0,
            representative_y_mm: 0.0,
            representative_rotation_deg: 0.0,
            representative_mirrored: false,
            instances: vec![FcInstance {
                refdes: "U1".to_string(),
                layer: "TOP".to_string(),
                x_mm: 0.0,
                y_mm: 0.0,
                rotation_deg: 0.0,
                mirrored: false,
                texts,
            }],
            pins,
            package_geometry,
            model3d: FcModel3d::default(),
        }
    }

    fn v2_geometry_group() -> FcFootprintGroup {
        build_group_from_skill(&v2_skill_group())
    }

    fn v2_param(key: &str, kind: &str, source: &str) -> FcParameter {
        FcParameter {
            key: key.to_string(),
            label: key.to_string(),
            kind: kind.to_string(),
            source: source.to_string(),
            enabled: true,
            ..FcParameter::default()
        }
    }

    fn v2_numeric(key: &str, source: &str, expected: f64, tolerance: f64) -> FcParameter {
        let mut parameter = v2_param(key, "numeric", source);
        parameter.expected = Some(expected);
        parameter.tolerance = Some(tolerance);
        parameter
    }

    fn v2_bool(key: &str, source: &str, expected: bool) -> FcParameter {
        let mut parameter = v2_param(key, "boolean", source);
        parameter.expected_bool = Some(expected);
        parameter
    }

    fn v2_enum(key: &str, source: &str, expected: &str) -> FcParameter {
        let mut parameter = v2_param(key, "enum", source);
        parameter.expected_text = expected.to_string();
        parameter
    }

    fn v2_point(
        key: &str,
        source: &str,
        datum: &str,
        targets: Vec<FcPointTarget>,
    ) -> FcParameter {
        let mut parameter = v2_param(key, "point", source);
        parameter.datum = datum.to_string();
        parameter.targets = targets;
        parameter
    }

    fn v2_target(
        pins: Vec<&str>,
        x: f64,
        y: f64,
        tolerance: f64,
    ) -> FcPointTarget {
        FcPointTarget {
            pin_numbers: pins.into_iter().map(str::to_string).collect(),
            expected_x: Some(x),
            expected_y: Some(y),
            tolerance_x: Some(tolerance),
            tolerance_y: Some(tolerance),
            radial_tolerance: None,
        }
    }

    #[test]
    fn v1_templates_migrate_and_v2_validation_rejects_invalid_rules() {
        let raw = serde_json::json!({
            "schemaVersion": 1,
            "id": "fcs_legacy",
            "name": "Legacy Spec",
            "footprintName": "QFN_LEGACY",
            "mountType": "SMD",
            "exposedPinNumbers": ["33"],
            "unit": "mm",
            "parameters": [
                {"key": "padWidth", "label": "Pad width", "kind": "numeric", "expected": 0.25, "tolerance": 0.05, "unit": "mm", "enabled": true},
                {"key": "legacyCustom", "label": "Legacy custom", "kind": "numeric", "expected": 1.0, "tolerance": 0.1, "unit": "mm", "enabled": true}
            ],
            "referenceImages": []
        });
        let mut legacy: FcTemplate = serde_json::from_value(raw).unwrap();
        normalize_validate_template(&mut legacy).unwrap();
        assert_eq!(legacy.schema_version, FC_TEMPLATE_SCHEMA_VERSION);
        assert_eq!(legacy.exposed_pin_numbers, vec!["33"]);
        assert_eq!(legacy.pin_role_overrides.exposed_pin_numbers, vec!["33"]);
        assert_eq!(legacy.parameters[0].source, FC_SOURCE_DATASHEET);
        assert_eq!(legacy.parameters[0].kind, FC_KIND_NUMERIC);
        assert_eq!(legacy.parameters[1].source, FC_SOURCE_DATASHEET);

        let mut conflict = legacy.clone();
        conflict.pin_role_overrides.mechanical_pin_numbers = vec!["33".to_string()];
        assert_eq!(
            normalize_validate_template(&mut conflict).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );

        let mut bad_custom = base_template("Bad custom", "FP");
        bad_custom.id = "fcs_test".to_string();
        let mut custom = v2_param("customFlag", "boolean", FC_SOURCE_DATASHEET);
        custom.label = "Custom flag".to_string();
        custom.expected_bool = Some(true);
        bad_custom.parameters.push(custom);
        assert_eq!(
            normalize_validate_template(&mut bad_custom).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );

        let mut bad_point = base_template("Bad point", "FP");
        bad_point.id = "fcs_test".to_string();
        let point = v2_point(
            "locatingHolePosition",
            FC_SOURCE_DATASHEET,
            "",
            vec![v2_target(vec!["#6"], 1.5, 1.5, 0.05)],
        );
        bad_point.parameters.push(point);
        assert_eq!(
            normalize_validate_template(&mut bad_point).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );

        let mut bad_tolerance = base_template("Bad tolerance", "FP");
        bad_tolerance.id = "fcs_test".to_string();
        let mut point = v2_point(
            "locatingHolePosition",
            FC_SOURCE_DATASHEET,
            "body_center",
            vec![v2_target(vec!["#4"], 1.5, 1.5, -0.05)],
        );
        point.targets[0].radial_tolerance = None;
        bad_tolerance.parameters.push(point);
        assert_eq!(
            normalize_validate_template(&mut bad_tolerance).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );

        let mut bad_selector = base_template("Bad selector", "FP");
        bad_selector.id = "fcs_test".to_string();
        let mut marker = v2_bool("pin1MarkerPresent", FC_SOURCE_DESIGN_SPEC, true);
        marker.marker_selector = "unknown=value".to_string();
        bad_selector.parameters.push(marker);
        assert_eq!(
            normalize_validate_template(&mut bad_selector).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );

        let mut bad_selector_key = base_template("Bad selector key", "FP");
        bad_selector_key.id = "fcs_test".to_string();
        let mut width = v2_numeric("padWidth", FC_SOURCE_DATASHEET, 0.25, 0.05);
        width.marker_selector = "geom_marker".to_string();
        bad_selector_key.parameters.push(width);
        assert_eq!(
            normalize_validate_template(&mut bad_selector_key).unwrap_err().code,
            "FC_TEMPLATE_INVALID"
        );

        let mut valid = base_template("V2 Spec", "V2_TEST");
        valid.standard_refs.datasheet.document = "  QFN32 datasheet  ".to_string();
        valid.standard_refs.datasheet.revision = "Rev A".to_string();
        valid.standard_refs.design_spec.document = "BoomFlow design spec".to_string();
        valid.parameters.push(v2_point(
            "locatingHolePosition",
            FC_SOURCE_DATASHEET,
            "body_center",
            vec![v2_target(vec!["#6"], 1.5, 1.5, 0.05)],
        ));
        valid.parameters.push(v2_bool(
            "pin1MarkerPresent",
            FC_SOURCE_DESIGN_SPEC,
            true,
        ));
        let mut marker_type = v2_enum("pin1MarkerType", FC_SOURCE_DESIGN_SPEC, "dot");
        marker_type.marker_selector =
            "layer=PACKAGE GEOMETRY/SILKSCREEN_TOP;type=circle;center=-2.75,-1.55".to_string();
        valid.parameters.push(marker_type);
        valid.parameters.push(v2_enum(
            "originConvention",
            FC_SOURCE_DESIGN_SPEC,
            "body_center",
        ));
        valid.parameters.push(v2_enum(
            "refdesPlacement",
            FC_SOURCE_DESIGN_SPEC,
            "inside",
        ));
        valid.parameters.push(v2_enum(
            "refdesRotation",
            FC_SOURCE_DESIGN_SPEC,
            "0, 90",
        ));
        valid.parameters.push(v2_bool(
            "placeBoundPresent",
            FC_SOURCE_DATASHEET,
            true,
        ));
        let normalized = normalize_for_test(valid);
        assert_eq!(normalized.standard_refs.datasheet.document, "QFN32 datasheet");
        assert_eq!(normalized.parameters[0].datum, "body_center");
        assert_eq!(normalized.parameters[0].unit, "mm");
        assert_eq!(normalized.parameters[1].kind, FC_KIND_BOOLEAN);
        assert_eq!(normalized.parameters[2].expected_text, "circle");
        assert_eq!(
            normalized.parameters[2].marker_selector,
            "layer=PACKAGE GEOMETRY/SILKSCREEN_TOP;type=circle;center=-2.75,-1.55"
        );
        assert_eq!(normalized.parameters[4].expected_text, "inside");
        assert_eq!(normalized.parameters[5].expected_text, "0,90");
    }

    #[test]
    fn v2_geometry_refdes_measurements_and_warnings() {
        let group = v2_geometry_group();
        assert_eq!(group.pin_count, 5);
        assert_eq!(group.locating_hole_count, 1);
        assert_eq!(group.mechanical_pin_count, 0);
        assert_eq!(group.pins[4].pad_class, FC_PAD_CLASS_EXPOSED);
        assert_eq!(group.pins[5].pad_class, FC_PAD_CLASS_LOCATING_HOLE);
        assert_eq!(measure(&group, "pinCount").min, Some(5.0));
        assert_eq!(measure(&group, "locatingHoleCount").min, Some(1.0));
        let locating_diameter = measure(&group, "locatingHoleDiameter");
        assert!(locating_diameter.available);
        assert!((locating_diameter.min.unwrap() - 0.65).abs() < 1e-6);

        assert_eq!(measure(&group, "placeBoundPresent").value_text, "true");
        assert!((measure(&group, "placeBoundWidth").min.unwrap() - 5.0).abs() < 1e-6);
        assert_eq!(measure(&group, "assemblyBodyPresent").value_text, "true");
        assert!((measure(&group, "assemblyBodyWidth").min.unwrap() - 5.0).abs() < 1e-6);
        assert!((measure(&group, "assemblyBodyHeight").min.unwrap() - 5.0).abs() < 1e-6);
        assert_eq!(measure(&group, "silkOutlinePresent").value_text, "true");
        assert!((measure(&group, "silkOutlineWidth").min.unwrap() - 5.4).abs() < 1e-6);
        assert!((measure(&group, "silkOutlineHeight").min.unwrap() - 5.4).abs() < 1e-6);
        let line_width = measure(&group, "silkOutlineLineWidth");
        assert!(line_width.available);
        assert!((line_width.min.unwrap() - 0.15).abs() < 1e-6);
        assert!((line_width.max.unwrap() - 0.15).abs() < 1e-6);
        assert_eq!(measure(&group, "pin1MarkerPresent").value_text, "true");
        assert_eq!(measure(&group, "pin1MarkerType").value_text, "circle");
        assert!((measure(&group, "pin1MarkerSize").min.unwrap() - 0.6).abs() < 1e-6);
        assert!((measure(&group, "pin1MarkerLineWidth").min.unwrap() - 0.2).abs() < 1e-6);
        assert_eq!(measure(&group, "refdesSilkPresent").value_text, "true");
        assert_eq!(measure(&group, "refdesAssemblyPresent").value_text, "true");
        assert_eq!(measure(&group, "refdesTextMatchesRefdes").value_text, "true");
        assert!((measure(&group, "refdesTextHeight").min.unwrap() - 1.27).abs() < 1e-6);
        assert!((measure(&group, "refdesTextLineWidth").min.unwrap() - 0.15).abs() < 1e-6);
        assert_eq!(measure(&group, "refdesRotation").value_text, "0");
        assert_eq!(measure(&group, "refdesPlacement").value_text, "inside");
        assert_eq!(measure(&group, "refdesInsidePlaceBound").value_text, "true");

        let analysis = analyze_geometry(&group);
        let marker_index = analysis.marker_index.expect("auto marker");
        assert_eq!(group.package_geometry[marker_index].id, "geom_marker");
        assert!(!analysis.marker_ambiguous);
        let manual = analyze_geometry_with_selector(
            &group,
            "layer=PACKAGE GEOMETRY/SILKSCREEN_TOP;type=circle;center=-2.75,-1.55",
        );
        assert_eq!(manual.marker_index, Some(marker_index));
        let unmatched = analyze_geometry_with_selector(&group, "id=missing_geom");
        assert_eq!(unmatched.marker_missing_reason, "selector_unmatched");

        let mut template = template_for("V2_TEST");
        template.parameters.push(v2_numeric(
            "padWidth",
            FC_SOURCE_DATASHEET,
            0.3,
            0.05,
        ));
        let template = normalize_for_test(template);
        let result = evaluate_group(&group, Some(&template), None, None, None, None).unwrap();
        let warning_categories: Vec<&str> = result
            .warnings
            .iter()
            .filter(|warning| warning.code == "unconfigured_category")
            .map(|warning| warning.category.as_str())
            .collect();
        for category in [
            FC_CATEGORY_EXPOSED,
            FC_CATEGORY_LOCATING_HOLE,
            FC_CATEGORY_BODY,
            FC_CATEGORY_SILK_OUTLINE,
            FC_CATEGORY_PIN1_MARKER,
            FC_CATEGORY_REFDES,
        ] {
            assert!(
                warning_categories.contains(&category),
                "missing warning for {category}: {warning_categories:?}"
            );
        }
        assert!(!warning_categories.contains(&FC_CATEGORY_MECHANICAL_PIN));
        let exposed_warning = result
            .warnings
            .iter()
            .find(|warning| warning.category == FC_CATEGORY_EXPOSED)
            .unwrap();
        assert_eq!(exposed_warning.pins, vec!["33"]);
        let locating_warning = result
            .warnings
            .iter()
            .find(|warning| warning.category == FC_CATEGORY_LOCATING_HOLE)
            .unwrap();
        assert_eq!(locating_warning.pins, vec!["#6"]);
    }

    #[test]
    fn v2_point_origin_marker_model3d_and_geometry_comparisons() {
        let group = v2_geometry_group();
        let mut template = template_for("V2_TEST");
        template.standard_refs.datasheet.document = "QFN32 datasheet".to_string();
        template.standard_refs.design_spec.document = "BoomFlow design spec".to_string();
        template.parameters.extend(vec![
            v2_numeric("padWidth", FC_SOURCE_DATASHEET, 0.3, 0.05),
            v2_numeric("exposedPadWidth", FC_SOURCE_DATASHEET, 2.0, 0.05),
            v2_numeric("locatingHoleCount", FC_SOURCE_DATASHEET, 1.0, 0.0),
            v2_numeric("locatingHoleDiameter", FC_SOURCE_DATASHEET, 0.65, 0.05),
            v2_point(
                "locatingHolePosition",
                FC_SOURCE_DATASHEET,
                "body_center",
                vec![v2_target(vec!["#6"], 1.5, 1.5, 0.05)],
            ),
            v2_bool("placeBoundPresent", FC_SOURCE_DATASHEET, true),
            v2_numeric("placeBoundWidth", FC_SOURCE_DATASHEET, 5.0, 0.05),
            v2_bool("assemblyBodyPresent", FC_SOURCE_DATASHEET, true),
            v2_numeric("assemblyBodyWidth", FC_SOURCE_DATASHEET, 5.0, 0.05),
            v2_numeric("assemblyBodyHeight", FC_SOURCE_DATASHEET, 5.0, 0.05),
            v2_bool("model3dPresent", FC_SOURCE_DATASHEET, true),
            v2_numeric("model3dEnvelopeX", FC_SOURCE_DATASHEET, 5.0, 0.1),
            v2_bool("silkOutlinePresent", FC_SOURCE_DESIGN_SPEC, true),
            v2_numeric("silkOutlineWidth", FC_SOURCE_DESIGN_SPEC, 5.4, 0.1),
            v2_numeric("silkOutlineHeight", FC_SOURCE_DESIGN_SPEC, 5.4, 0.1),
            v2_numeric("silkOutlineLineWidth", FC_SOURCE_DESIGN_SPEC, 0.15, 0.02),
            v2_bool("pin1MarkerPresent", FC_SOURCE_DESIGN_SPEC, true),
            v2_enum("pin1MarkerType", FC_SOURCE_DESIGN_SPEC, "circle"),
            v2_numeric("pin1MarkerSize", FC_SOURCE_DESIGN_SPEC, 0.6, 0.05),
            v2_numeric("pin1MarkerLineWidth", FC_SOURCE_DESIGN_SPEC, 0.2, 0.05),
            v2_point(
                "pin1MarkerPosition",
                FC_SOURCE_DESIGN_SPEC,
                "pin1",
                vec![v2_target(vec![], -0.45, 0.55, 0.05)],
            ),
            v2_enum("originConvention", FC_SOURCE_DESIGN_SPEC, "body_center"),
            v2_numeric("originOffsetX", FC_SOURCE_DESIGN_SPEC, 0.0, 0.05),
            v2_bool("refdesSilkPresent", FC_SOURCE_DESIGN_SPEC, true),
            v2_bool("refdesAssemblyPresent", FC_SOURCE_DESIGN_SPEC, true),
            v2_bool("refdesTextMatchesRefdes", FC_SOURCE_DESIGN_SPEC, true),
            v2_numeric("refdesTextHeight", FC_SOURCE_DESIGN_SPEC, 1.27, 0.05),
            v2_numeric("refdesTextLineWidth", FC_SOURCE_DESIGN_SPEC, 0.15, 0.02),
            v2_enum("refdesPlacement", FC_SOURCE_DESIGN_SPEC, "inside"),
            v2_enum("refdesRotation", FC_SOURCE_DESIGN_SPEC, "0"),
            v2_bool("refdesInsidePlaceBound", FC_SOURCE_DESIGN_SPEC, true),
        ]);
        for parameter in &mut template.parameters {
            if parameter.key == "originOffsetX" {
                parameter.datum = "place_bound_center".to_string();
            }
            if parameter.key == "originConvention" {
                parameter.tolerance = Some(0.05);
            }
        }
        let template = normalize_for_test(template);
        let result = evaluate_group(&group, Some(&template), None, None, None, None).unwrap();
        assert!(result.warnings.is_empty(), "warnings: {:?}", result.warnings);
        assert_eq!(comparison(&result, "padWidth").standard_source, FC_SOURCE_DATASHEET);
        assert_eq!(comparison(&result, "padWidth").category, FC_CATEGORY_ELECTRICAL);
        assert_eq!(
            comparison(&result, "silkOutlineWidth").standard_source,
            FC_SOURCE_DESIGN_SPEC
        );
        assert_eq!(
            comparison(&result, "silkOutlineWidth").category,
            FC_CATEGORY_SILK_OUTLINE
        );
        assert_eq!(result.standard_refs.datasheet.document, "QFN32 datasheet");

        for key in [
            "padWidth",
            "exposedPadWidth",
            "locatingHoleCount",
            "locatingHoleDiameter",
            "locatingHolePosition",
            "placeBoundPresent",
            "placeBoundWidth",
            "assemblyBodyPresent",
            "assemblyBodyWidth",
            "assemblyBodyHeight",
            "silkOutlinePresent",
            "silkOutlineWidth",
            "silkOutlineHeight",
            "silkOutlineLineWidth",
            "pin1MarkerPresent",
            "pin1MarkerType",
            "pin1MarkerSize",
            "pin1MarkerLineWidth",
            "pin1MarkerPosition",
            "originConvention",
            "originOffsetX",
            "refdesSilkPresent",
            "refdesAssemblyPresent",
            "refdesTextMatchesRefdes",
            "refdesTextHeight",
            "refdesTextLineWidth",
            "refdesPlacement",
            "refdesRotation",
            "refdesInsidePlaceBound",
        ] {
            assert_eq!(
                comparison(&result, key).status,
                "pass",
                "key {key} failed: {:?}",
                comparison(&result, key)
            );
        }
        let locating_position = comparison(&result, "locatingHolePosition");
        assert_eq!(locating_position.datum, "body_center");
        assert_eq!(locating_position.instance_results.len(), 1);
        assert_eq!(locating_position.instance_results[0].label, "#6");
        let locating_item = &locating_position.instance_results[0];
        assert!(locating_item.measured_x.is_some());
        assert!(locating_item.measured_y.is_some());
        assert!(locating_item.local_x.is_some());
        assert!(locating_item.local_y.is_some());
        let origin_item = &comparison(&result, "originOffsetX").instance_results[0];
        assert!(origin_item.local_x.is_some());
        assert!(origin_item.local_y.is_some());
        assert!(locating_position.instance_results[0]
            .measured_text
            .contains("(1.50, 1.50)"));
        let marker_position = comparison(&result, "pin1MarkerPosition");
        assert_eq!(marker_position.datum, "pin1");
        assert!(marker_position.instance_results[0]
            .measured_text
            .contains("(-0.45, 0.55)"));
        assert_eq!(
            comparison(&result, "originConvention").measured_text,
            "body_center"
        );
        assert_eq!(comparison(&result, "originOffsetX").datum, "place_bound_center");
        assert_eq!(comparison(&result, "model3dPresent").status, "unable");
        assert_eq!(
            comparison(&result, "model3dPresent").reason_code,
            "model3d_unavailable"
        );
        assert_eq!(comparison(&result, "model3dEnvelopeX").status, "unable");
        assert_eq!(
            comparison(&result, "model3dEnvelopeX").reason_code,
            "model3d_unavailable"
        );
        let height = comparison(&result, "refdesTextHeight");
        assert_eq!(height.instance_results.len(), 2);
        assert!(height.measured_display.contains("1.27"));

        let mut shifted = group.clone();
        for object in &mut shifted.package_geometry {
            if object.layer == "PACKAGE GEOMETRY/ASSEMBLY_TOP" {
                object.bbox.min_x_mm += 1.0;
                object.bbox.max_x_mm += 1.0;
                for segment in &mut object.segments {
                    segment.x1_mm += 1.0;
                    segment.x2_mm += 1.0;
                    if let Some(center_x) = &mut segment.center_x_mm {
                        *center_x += 1.0;
                    }
                }
            }
        }
        recompute_group_measurements(&mut shifted);
        let mut alternative = template.clone();
        for parameter in &mut alternative.parameters {
            if parameter.key == "originConvention" {
                parameter.expected_text = "body_center,place_bound_center".to_string();
            }
        }
        let alternative = normalize_for_test(alternative);
        let alternative_result =
            evaluate_group(&shifted, Some(&alternative), None, None, None, None).unwrap();
        assert_eq!(
            comparison(&alternative_result, "originConvention").status,
            "pass"
        );
        assert_eq!(comparison(&alternative_result, "originOffsetX").status, "pass");
        let mut single_template = alternative.clone();
        for parameter in &mut single_template.parameters {
            if parameter.key == "originConvention" {
                parameter.expected_text = "body_center".to_string();
            }
        }
        let single_template = normalize_for_test(single_template);
        let shifted_single =
            evaluate_group(&shifted, Some(&single_template), None, None, None, None).unwrap();
        let origin_fail = comparison(&shifted_single, "originConvention");
        assert_eq!(origin_fail.status, "fail");
        assert_eq!(origin_fail.reason_code, "origin_convention_mismatch");
        assert_eq!(comparison(&shifted_single, "originOffsetX").status, "pass");

        let mut bad_template = template.clone();
        for parameter in &mut bad_template.parameters {
            match parameter.key.as_str() {
                "locatingHolePosition" => {
                    parameter.targets[0].expected_x = Some(1.8);
                }
                "pin1MarkerPosition" => {
                    parameter.targets[0].expected_y = Some(0.1);
                }
                _ => {}
            }
        }
        let bad_template = normalize_for_test(bad_template);
        let bad_result =
            evaluate_group(&group, Some(&bad_template), None, None, None, None).unwrap();
        assert_eq!(comparison(&bad_result, "locatingHolePosition").status, "fail");
        assert_eq!(
            comparison(&bad_result, "locatingHolePosition").reason_code,
            "position_out_of_tolerance"
        );
        assert_eq!(
            comparison(&bad_result, "pin1MarkerPosition").reason_code,
            "position_out_of_tolerance"
        );
        let mut selector_template = template.clone();
        for parameter in &mut selector_template.parameters {
            if matches!(
                parameter.key.as_str(),
                "pin1MarkerPresent" | "pin1MarkerType" | "pin1MarkerSize" | "pin1MarkerLineWidth"
            ) {
                parameter.marker_selector =
                    "layer=PACKAGE GEOMETRY/SILKSCREEN_TOP;type=circle;center=9,9".to_string();
            }
        }
        let selector_template = normalize_for_test(selector_template);
        let selector_result =
            evaluate_group(&group, Some(&selector_template), None, None, None, None).unwrap();
        assert_eq!(comparison(&selector_result, "pin1MarkerPresent").status, "review");
        assert_eq!(
            comparison(&selector_result, "pin1MarkerPresent").reason_code,
            "selector_unmatched"
        );
        assert_eq!(comparison(&selector_result, "pin1MarkerType").status, "review");
        assert_eq!(comparison(&selector_result, "pin1MarkerSize").status, "review");
        assert_eq!(
            comparison(&selector_result, "pin1MarkerSize").reason_code,
            "selector_unmatched"
        );

        let mut missing_target = template.clone();
        for parameter in &mut missing_target.parameters {
            if parameter.key == "locatingHolePosition" {
                parameter.targets[0].pin_numbers = vec!["99".to_string()];
            }
        }
        let missing_target = normalize_for_test(missing_target);
        let missing_result =
            evaluate_group(&group, Some(&missing_target), None, None, None, None).unwrap();
        assert_eq!(
            comparison(&missing_result, "locatingHolePosition").status,
            "unable"
        );
        assert_eq!(
            comparison(&missing_result, "locatingHolePosition").reason_code,
            "target_pin_not_found"
        );
    }

    #[test]
    fn v2_refdes_comparisons_capture_instance_results() {
        let mut group = v2_geometry_group();
        let mut second = group.instances[0].clone();
        second.refdes = "U2".to_string();
        for text in &mut second.texts {
            text.refdes = "U2".to_string();
            text.text = "U2".to_string();
        }
        group.instances.push(second);
        group.instance_count = 2;
        group.refdes.push("U2".to_string());
        recompute_group_measurements(&mut group);

        let mut template = template_for("V2_TEST");
        template.parameters.extend(vec![
            v2_bool("refdesSilkPresent", FC_SOURCE_DESIGN_SPEC, true),
            v2_bool("refdesAssemblyPresent", FC_SOURCE_DESIGN_SPEC, true),
            v2_bool("refdesTextMatchesRefdes", FC_SOURCE_DESIGN_SPEC, true),
            v2_numeric("refdesTextHeight", FC_SOURCE_DESIGN_SPEC, 1.27, 0.05),
            v2_numeric("refdesTextLineWidth", FC_SOURCE_DESIGN_SPEC, 0.15, 0.02),
            v2_enum("refdesRotation", FC_SOURCE_DESIGN_SPEC, "0,90"),
            v2_enum("refdesPlacement", FC_SOURCE_DESIGN_SPEC, "inside"),
            v2_bool("refdesInsidePlaceBound", FC_SOURCE_DESIGN_SPEC, true),
        ]);
        let template = normalize_for_test(template);
        let result = evaluate_group(&group, Some(&template), None, None, None, None).unwrap();
        for key in [
            "refdesSilkPresent",
            "refdesAssemblyPresent",
            "refdesTextMatchesRefdes",
            "refdesTextHeight",
            "refdesTextLineWidth",
            "refdesRotation",
            "refdesPlacement",
            "refdesInsidePlaceBound",
        ] {
            assert_eq!(comparison(&result, key).status, "pass", "key {key}");
        }
        assert_eq!(
            comparison(&result, "refdesTextHeight").instance_results.len(),
            4
        );
        assert_eq!(
            comparison(&result, "refdesSilkPresent").instance_results.len(),
            2
        );

        let mut mutated = group.clone();
        mutated.instances[1]
            .texts
            .retain(|text| !text.layer.contains("ASSEMBLY"));
        for text in &mut mutated.instances[1].texts {
            text.height_mm = 1.0;
            text.rotation_deg = 45.0;
            text.text = "U9".to_string();
        }
        recompute_group_measurements(&mut mutated);
        let result = evaluate_group(&mutated, Some(&template), None, None, None, None).unwrap();
        let assembly = comparison(&result, "refdesAssemblyPresent");
        assert_eq!(assembly.status, "fail");
        assert_eq!(assembly.reason_code, "missing_refdes");
        assert_eq!(assembly.instance_results.len(), 2);
        assert_eq!(assembly.instance_results[1].label, "U2");
        assert_eq!(assembly.instance_results[1].status, "fail");
        let matches = comparison(&result, "refdesTextMatchesRefdes");
        assert_eq!(matches.status, "fail");
        assert_eq!(matches.reason_code, "refdes_text_mismatch");
        let height = comparison(&result, "refdesTextHeight");
        assert_eq!(height.status, "fail");
        assert_eq!(height.reason_code, "out_of_tolerance");
        assert!(height.worst_label.contains("U2"));
        let rotation = comparison(&result, "refdesRotation");
        assert_eq!(rotation.status, "fail");
        assert_eq!(rotation.reason_code, "refdes_rotation_mismatch");
        assert_eq!(rotation.measured_text, "0,45");

        let mut outside = group.clone();
        for text in &mut outside.instances[1].texts {
            text.bbox = Some(test_bbox(3.0, 3.0, 4.0, 4.0));
            text.rotation_deg = 45.0;
        }
        recompute_group_measurements(&mut outside);
        let result = evaluate_group(&outside, Some(&template), None, None, None, None).unwrap();
        let placement = comparison(&result, "refdesPlacement");
        assert_eq!(placement.status, "fail");
        assert_eq!(placement.reason_code, "refdes_outside_place_bound");
        assert_eq!(placement.worst_label, "U2");
        let inside = comparison(&result, "refdesInsidePlaceBound");
        assert_eq!(inside.status, "fail");
        assert_eq!(inside.reason_code, "refdes_outside_place_bound");
        assert_eq!(inside.worst_label, "U2");
        let rotation = comparison(&result, "refdesRotation");
        assert_eq!(rotation.reason_code, "multiple_refdes_failures");
        assert!(rotation.reason_detail.contains("U2"));
    }

    #[test]
    fn v2_markdown_and_report_include_source_summary_warnings_and_standard_refs() {
        let workspace = TempWorkspace::new("v2_report");
        let dir = workspace.dir();
        let group = v2_geometry_group();
        let snapshot = snapshot_from_groups(vec![group]);
        let mut template = template_for("V2_TEST");
        template.name = "V2 QFN Spec".to_string();
        template.standard_refs.datasheet.document = "QFN32 datasheet".to_string();
        template.standard_refs.datasheet.revision = "Rev A".to_string();
        template.standard_refs.design_spec.document = "BoomFlow design spec".to_string();
        template.standard_refs.design_spec.version = "v2".to_string();
        template.parameters.extend(vec![
            v2_numeric("padWidth", FC_SOURCE_DATASHEET, 0.3, 0.05),
            v2_numeric("locatingHoleDiameter", FC_SOURCE_DATASHEET, 0.65, 0.05),
            v2_point(
                "locatingHolePosition",
                FC_SOURCE_DATASHEET,
                "body_center",
                vec![v2_target(vec!["#6"], 1.5, 1.5, 0.05)],
            ),
            v2_numeric("model3dEnvelopeX", FC_SOURCE_DATASHEET, 5.0, 0.1),
            v2_bool("silkOutlinePresent", FC_SOURCE_DESIGN_SPEC, true),
            v2_numeric("silkOutlineWidth", FC_SOURCE_DESIGN_SPEC, 5.4, 0.1),
            v2_numeric("refdesTextHeight", FC_SOURCE_DESIGN_SPEC, 1.27, 0.05),
            v2_enum("originConvention", FC_SOURCE_DESIGN_SPEC, "body_center"),
        ]);
        for parameter in &mut template.parameters {
            if parameter.key == "originConvention" {
                parameter.tolerance = Some(0.05);
            }
        }
        let saved = save_template_in(dir, template, Vec::new()).unwrap();
        let mut bindings = HashMap::new();
        bindings.insert("V2_TEST".to_string(), saved.template.id.clone());
        let input = FcEvaluateInput {
            snapshot_id: snapshot.snapshot_id.clone(),
            bindings,
            manual_values: HashMap::new(),
            manual_distances: HashMap::new(),
            overlay_reviews: HashMap::new(),
            overrides: HashMap::new(),
        };
        let report = evaluate_report_for_snapshot(dir, &snapshot, &input).unwrap();
        assert_eq!(report.schema_version, FC_TEMPLATE_SCHEMA_VERSION);
        let datasheet = report
            .source_summaries
            .iter()
            .find(|item| item.source == FC_SOURCE_DATASHEET)
            .unwrap();
        assert_eq!(datasheet.total, 4);
        assert_eq!(datasheet.pass, 3);
        assert_eq!(datasheet.unable, 1);
        let design_spec = report
            .source_summaries
            .iter()
            .find(|item| item.source == FC_SOURCE_DESIGN_SPEC)
            .unwrap();
        assert_eq!(design_spec.total, 4);
        assert_eq!(design_spec.pass, 4);
        let group_result = &report.groups[0];
        assert_eq!(
            group_result.standard_refs.datasheet.document,
            "QFN32 datasheet"
        );
        assert!(group_result.warnings.iter().any(|warning| {
            warning.code == "unconfigured_category"
                && warning.category == FC_CATEGORY_EXPOSED
        }));
        assert!(group_result.warnings.iter().any(|warning| {
            warning.code == "unconfigured_category"
                && warning.category == FC_CATEGORY_PIN1_MARKER
        }));
        let report_json = serde_json::to_value(&report).unwrap();
        assert!(report_json["sourceSummaries"].is_array());
        assert!(report_json["groups"][0]["warnings"].is_array());
        assert!(report_json["groups"][0]["standardRefs"]["datasheet"]["document"]
            .as_str()
            .unwrap()
            .contains("QFN32 datasheet"));
        let position_json = report_json["groups"][0]["comparisons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["key"] == "locatingHolePosition")
            .unwrap();
        assert_eq!(
            position_json["instanceResults"].as_array().unwrap().len(),
            1
        );
        assert_eq!(position_json["standardSource"], FC_SOURCE_DATASHEET);
        let position_item = &position_json["instanceResults"][0];
        assert!(position_item["measuredX"].is_number());
        assert!(position_item["measuredY"].is_number());
        assert!(position_item["localX"].is_number());
        assert!(position_item["localY"].is_number());

        let zh_markdown = render_markdown_report(&report, "zh-CN");
        assert!(zh_markdown.contains("按标准来源统计"));
        assert!(zh_markdown.contains("规格书"));
        assert!(zh_markdown.contains("封装设计规范"));
        assert!(zh_markdown.contains("未覆盖类别告警"));
        assert!(zh_markdown.contains("外露焊盘提示"));
        assert!(zh_markdown.contains("实例明细"));
        assert!(zh_markdown.contains("实测（相对基准）"));
        assert!(zh_markdown.contains("局部坐标"));
        assert!(zh_markdown.contains("| 参数 | 标准来源 | 对象类别 | 基准 |"));
        assert!(zh_markdown.contains("QFN32 datasheet"));
        assert!(zh_markdown.contains("BoomFlow design spec"));
        assert!(zh_markdown.contains("3D 模型数据不可用"));
        assert!(zh_markdown.contains("#6"));
        assert!(zh_markdown.contains("U1@SILKSCREEN_TOP"));
        let en_markdown = render_markdown_report(&report, "en-US");
        assert!(en_markdown.contains("Summary by standard source"));
        assert!(en_markdown.contains("Coverage warnings"));
        assert!(en_markdown.contains("Instance results"));
        assert!(en_markdown.contains("Measured (datum relative)"));
        assert!(en_markdown.contains("Local coordinates"));
        assert!(en_markdown.contains("| Parameter | Source | Category | Datum |"));
        assert!(en_markdown.contains("3D model data is unavailable"));
    }

    #[test]
    fn skill_v2_snapshot_json_contract_parses_into_rust_models() {
        let raw: serde_json::Value = serde_json::from_str(r#"{

            "ok": true,
            "designName": "demo.brd",
            "designPath": "C:/work/demo.brd",
            "units": "mils",
            "accuracy": 2,
            "readOnly": true,
            "designModified": false,
            "allegroVersion": "17.4",
            "componentCount": 1,
            "symbolCount": 1,
            "uniqueGroupCount": 1,
            "warnings": [],
            "groups": [{
                "footprintName": "FP_V2",
                "symbolName": "FP_V2",
                "representativeXMm": 0.0,
                "representativeYMm": 0.0,
                "representativeRotationDeg": 0.0,
                "representativeMirrored": false,
                "instances": [{
                    "refdes": "U1",
                    "layer": "TOP",
                    "xMm": 0.0,
                    "yMm": 0.0,
                    "rotationDeg": 0.0,
                    "mirrored": false,
                    "texts": [{
                        "refdes": "",
                        "layer": "REF DES/SILKSCREEN_TOP",
                        "text": "U1",
                        "xMm": 0.0,
                        "yMm": 2.0,
                        "rotationDeg": 0.0,
                        "mirrored": false,
                        "bbox": {"minXMm": -0.5, "minYMm": 1.8, "maxXMm": 0.5, "maxYMm": 2.2},
                        "hasBbox": true,
                        "heightMm": 1.27,
                        "lineWidthMm": 0.15,
                        "widthMm": 0.9,
                        "charSpaceMm": 0.13,
                        "metricsValid": true
                    }]
                }],
                "pins": [{
                    "number": "1",
                    "padstack": "PS1",
                    "xMm": -2.3,
                    "yMm": -2.1,
                    "rotationDeg": 0.0,
                    "isThrough": false,
                    "isMechanical": false,
                    "padWidthMm": 0.3,
                    "padHeightMm": 0.8,
                    "padFigure": "RECTANGLE",
                    "padValid": true,
                    "holeType": "NONE",
                    "drillDiameterMm": 0.0,
                    "drillWidthMm": 0.0,
                    "drillHeightMm": 0.0,
                    "plating": "PLATED",
                    "padstackUsage": "SMD"
                }],
                "packageGeometry": [{
                    "id": "geom_1",
                    "layer": "PACKAGE GEOMETRY/SILKSCREEN_TOP",
                    "side": "TOP",
                    "objectKind": "path",
                    "bbox": {"minXMm": -2.7, "minYMm": -2.7, "maxXMm": 2.7, "maxYMm": 2.7},
                    "segments": [{
                        "kind": "arc",
                        "x1Mm": -2.75,
                        "y1Mm": -1.35,
                        "x2Mm": -2.75,
                        "y2Mm": -1.35,
                        "widthMm": 0.2,
                        "isCircle": true,
                        "centerXMm": -2.75,
                        "centerYMm": -1.55,
                        "radiusMm": 0.2
                    }],
                    "segmentCount": 1,
                    "truncated": false,
                    "shapeOnly": false,
                    "isCircle": false
                }],
                "model3d": {
                    "available": false,
                    "present": false,
                    "envelopeXMm": null,
                    "envelopeYMm": null,
                    "envelopeZMm": null,
                    "offsetXMm": null,
                    "offsetYMm": null,
                    "offsetZMm": null,
                    "rotationDeg": null,
                    "scale": null,
                    "reasonCode": "model3d_unavailable",
                    "reasonDetail": "3D model metadata is not exposed by the read-only Allegro SKILL snapshot.",
                    "source": "allegro_skill"
                }
            }]
        }"#).unwrap();
        let snapshot: SkillBoardSnapshot = serde_json::from_value(raw).unwrap();
        assert!(snapshot.ok);
        assert_eq!(snapshot.groups.len(), 1);
        let skill_group = &snapshot.groups[0];
        assert_eq!(skill_group.package_geometry.len(), 1);
        assert_eq!(skill_group.instances[0].texts.len(), 1);
        assert_eq!(skill_group.instances[0].texts[0].text, "U1");
        assert!(!skill_group.model3d.available);
        assert_eq!(skill_group.model3d.reason_code, "model3d_unavailable");
        let group = build_group_from_skill(skill_group);
        assert_eq!(group.package_geometry.len(), 1);
        assert!(group.package_geometry[0].is_circle);
        assert_eq!(group.instances[0].texts.len(), 1);
        assert_eq!(group.instances[0].texts[0].refdes, "U1");
        assert_eq!(group.model3d.reason_code, "model3d_unavailable");
    }

}
