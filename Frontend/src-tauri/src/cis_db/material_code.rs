use std::collections::HashSet;

pub const MIN_SERIAL: u32 = 1;
pub const MAX_SERIAL: u32 = 9999;

pub fn is_valid_prefix(prefix: &str) -> bool {
    let bytes = prefix.as_bytes();
    bytes.len() == 8
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b'.'
        && bytes[3].is_ascii_digit()
        && bytes[4].is_ascii_digit()
        && bytes[5] == b'.'
        && bytes[6].is_ascii_digit()
        && bytes[7].is_ascii_digit()
}

pub fn is_valid_material_code(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 13
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b'.'
        && bytes[3].is_ascii_digit()
        && bytes[4].is_ascii_digit()
        && bytes[5] == b'.'
        && bytes[6].is_ascii_digit()
        && bytes[7].is_ascii_digit()
        && bytes[8] == b'.'
        && bytes[9].is_ascii_digit()
        && bytes[10].is_ascii_digit()
        && bytes[11].is_ascii_digit()
        && bytes[12].is_ascii_digit()
}

pub fn serial_from_code(code: &str, prefix: &str) -> Option<u32> {
    if !is_valid_prefix(prefix) {
        return None;
    }
    let rest = code.strip_prefix(prefix)?.strip_prefix('.')?;
    if rest.len() != 4 || !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    rest.parse::<u32>().ok()
}

pub fn max_serial(existing_codes: &[String], prefix: &str) -> Option<u32> {
    existing_codes
        .iter()
        .filter_map(|code| serial_from_code(code.trim(), prefix))
        .max()
}

pub fn format_material_code(prefix: &str, serial: u32) -> Option<String> {
    if !is_valid_prefix(prefix) || !(MIN_SERIAL..=MAX_SERIAL).contains(&serial) {
        return None;
    }
    Some(format!("{prefix}.{serial:04}"))
}

/// Suggests sequential codes for `manual_codes` (parallel to rows). Manual
/// codes and existing codes are reserved; skipped rows do not consume a serial.
pub fn suggest_sequence(
    prefix: &str,
    existing_codes: &[String],
    manual_codes: &[Option<String>],
    skipped: &[bool],
) -> Vec<Option<String>> {
    let mut result = vec![None; manual_codes.len()];
    if !is_valid_prefix(prefix) {
        return result;
    }

    let mut used: HashSet<String> = existing_codes
        .iter()
        .map(|code| code.trim().to_string())
        .filter(|code| !code.is_empty())
        .collect();
    for manual in manual_codes.iter().flatten() {
        let trimmed = manual.trim();
        if !trimmed.is_empty() {
            used.insert(trimmed.to_string());
        }
    }

    let mut next = max_serial(existing_codes, prefix)
        .map(|serial| serial.saturating_add(1))
        .unwrap_or(MIN_SERIAL);

    for index in 0..manual_codes.len() {
        if skipped.get(index).copied().unwrap_or(false) {
            continue;
        }
        if manual_codes
            .get(index)
            .and_then(|value| value.as_deref())
            .map(str::trim)
            .is_some_and(|value| !value.is_empty())
        {
            continue;
        }
        while next <= MAX_SERIAL {
            let candidate = format!("{prefix}.{next:04}");
            next = next.saturating_add(1);
            if used.insert(candidate.clone()) {
                result[index] = Some(candidate);
                break;
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_prefix_and_material_code_format() {
        assert!(is_valid_prefix("01.14.01"));
        assert!(!is_valid_prefix("1.14.01"));
        assert!(!is_valid_prefix("01.14.1"));
        assert!(!is_valid_prefix("ab.14.01"));
        assert!(is_valid_material_code("01.14.01.0001"));
        assert!(is_valid_material_code("01.01.01.9999"));
        assert!(!is_valid_material_code("01.01.01.10000"));
        assert!(!is_valid_material_code("01.020.1.0820"));
        assert!(!is_valid_material_code("01-14-01-0001"));
    }

    #[test]
    fn extracts_serial_and_ignores_non_matching_prefixes() {
        assert_eq!(serial_from_code("01.02.01.0820", "01.02.01"), Some(820));
        assert_eq!(serial_from_code("01.02.01.0000", "01.02.01"), Some(0));
        assert_eq!(serial_from_code("01.02.02.0820", "01.02.01"), None);
        assert_eq!(serial_from_code("01.020.1.0820", "01.02.01"), None);
        let existing = vec![
            "01.02.01.0168".to_string(),
            "01.020.1.0820".to_string(),
            "01.02.01.0819".to_string(),
        ];
        assert_eq!(max_serial(&existing, "01.02.01"), Some(819));
    }

    #[test]
    fn suggests_sequential_codes_and_reserves_manual_codes() {
        let existing = vec!["01.14.01.0015".to_string()];
        let manual = vec![None, Some("01.14.01.0017".to_string()), None, None];
        let skipped = vec![false, false, false, true];
        let codes = suggest_sequence("01.14.01", &existing, &manual, &skipped);
        assert_eq!(
            codes,
            vec![
                Some("01.14.01.0016".to_string()),
                None,
                Some("01.14.01.0018".to_string()),
                None
            ]
        );
    }

    #[test]
    fn stops_suggesting_when_serial_exceeds_9999() {
        let existing = vec!["01.01.01.9998".to_string()];
        let codes = suggest_sequence(
            "01.01.01",
            &existing,
            &[None, None, None],
            &[false, false, false],
        );
        assert_eq!(
            codes,
            vec![Some("01.01.01.9999".to_string()), None, None]
        );
        let full = vec!["01.01.01.9999".to_string()];
        assert_eq!(
            suggest_sequence("01.01.01", &full, &[None], &[false]),
            vec![None]
        );
        assert_eq!(
            suggest_sequence("bad", &[], &[None], &[false]),
            vec![None]
        );
    }
}
