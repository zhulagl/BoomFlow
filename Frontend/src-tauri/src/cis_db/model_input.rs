use std::collections::HashSet;

use super::models::{
    CisParseModelsPayload, CisParseModelsResponse, CisParsedModelToken,
};

pub const MODEL_BATCH_LIMIT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelInputKind {
    Mpn,
    LcscCode,
    SpecDescription,
}

impl ModelInputKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mpn => "mpn",
            Self::LcscCode => "lcsc_code",
            Self::SpecDescription => "spec_description",
        }
    }
}

fn is_lcsc_code(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    bytes.len() >= 2
        && matches!(bytes[0], b'C' | b'c')
        && bytes[1..].iter().all(|byte| byte.is_ascii_digit())
}

fn is_c_package_case_code(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    if bytes.len() != 5
        || !matches!(bytes[0], b'C' | b'c')
        || !bytes[1..].iter().all(|byte| byte.is_ascii_digit())
    {
        return false;
    }
    matches!(
        &raw[1..],
        "0201" | "0402" | "0603" | "0805" | "1206" | "1210" | "1812" | "2010" | "2512"
            | "0204" | "0306" | "0508" | "0612" | "1020" | "1218"
    )
}

fn is_case_code(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    bytes.len() == 5
        && matches!(bytes[0], b'r' | b'c' | b'l')
        && bytes[1..].iter().all(|byte| byte.is_ascii_digit())
}

fn is_package_like(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    const PACKAGE_PREFIXES: &[&str] = &[
        "sot", "soic", "sop", "tssop", "msop", "ssop", "qfn", "dfn", "lqfp", "tqfp", "qfp",
        "bga", "wlcsp", "sod", "sma", "smb", "smc", "dip", "pdip", "sip", "to", "do", "hc-49",
        "hc-49s", "hc-49u", "hc-49us", "hc49", "hc49s", "dpak", "d2pak", "ll-34", "ll34", "melf",
        "mini-melf",
    ];
    PACKAGE_PREFIXES.iter().any(|prefix| {
        lower.strip_prefix(prefix).is_some_and(|rest| {
            rest.is_empty()
                || rest.starts_with(|ch: char| {
                    ch.is_ascii_digit() || ch == '-' || ch == '_' || ch == '('
                })
        })
    }) || lower.chars().all(|ch| ch.is_ascii_digit())
}

fn is_simple_value(raw: &str) -> bool {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    let mut prefix_end = 0usize;
    while prefix_end < bytes.len()
        && (bytes[prefix_end].is_ascii_digit() || bytes[prefix_end] == b'.')
    {
        prefix_end += 1;
    }
    if prefix_end == 0 {
        return false;
    }
    if prefix_end == bytes.len() {
        return true;
    }
    let rest = &trimmed[prefix_end..];
    let lower = rest.to_lowercase();
    const UNITS: &[&str] = &[
        "pf", "nf", "uf", "µf", "μf", "mf", "f", "ph", "nh", "uh", "µh", "μh", "mh", "h",
        "pa", "na", "ua", "µa", "μa", "ma", "a", "mv", "v", "kv", "mw", "w", "kw", "mohm",
        "ohm", "kohm", "megohm", "gohm", "ω", "kω", "mω", "k", "m", "r", "hz", "khz", "mhz",
        "ghz",
    ];
    if UNITS.iter().any(|unit| lower == *unit) {
        return true;
    }
    let mut chars = lower.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let tail: String = chars.collect();
    match first {
        'r' | 'k' | 'm' | 'g' | 'v' => {
            tail.is_empty()
                || (tail.chars().count() == 1 && tail.chars().all(|ch| ch.is_ascii_digit()))
        }
        'p' | 'n' | 'u' | 'µ' | 'μ' | 'h' | 'f' => {
            !tail.is_empty()
                && tail.chars().count() <= 3
                && tail.chars().all(|ch| ch.is_ascii_alphabetic())
        }
        _ => false,
    }
}

fn looks_like_mpn(raw: &str) -> bool {
    let has_letter = raw.chars().any(|ch| ch.is_ascii_alphabetic());
    let has_digit = raw.chars().any(|ch| ch.is_ascii_digit());
    let allowed = raw.chars().all(|ch| {
        ch.is_ascii_alphanumeric()
            || matches!(
                ch,
                '-' | '_' | '.' | '/' | '+' | '#' | '(' | ')' | ',' | '&' | '@' | ':'
            )
    });
    has_letter && has_digit && allowed
}

pub fn classify_model_input(raw: &str) -> ModelInputKind {
    let trimmed = raw.trim();
    if is_c_package_case_code(trimmed) {
        return ModelInputKind::SpecDescription;
    }
    if is_lcsc_code(trimmed) {
        return ModelInputKind::LcscCode;
    }
    if trimmed.is_empty()
        || !trimmed.is_ascii()
        || trimmed.chars().any(char::is_whitespace)
        || trimmed.contains('%')
        || is_case_code(trimmed)
        || is_package_like(trimmed)
        || is_simple_value(trimmed)
        || !looks_like_mpn(trimmed)
    {
        return ModelInputKind::SpecDescription;
    }
    ModelInputKind::Mpn
}

fn split_tokens(text: &str) -> Vec<String> {
    text.split(|ch: char| {
        matches!(
            ch,
            '\n' | '\r' | '\t' | ',' | '，' | ';' | '；'
        )
    })
    .map(str::trim)
    .filter(|token| !token.is_empty())
    .map(str::to_string)
    .collect()
}

pub fn parse_model_input(text: &str, limit: usize) -> CisParseModelsResponse {
    let raw_tokens = split_tokens(text);
    let token_count = raw_tokens.len();
    let mut seen: HashSet<String> = HashSet::new();
    let mut tokens = Vec::new();
    for raw in raw_tokens {
        let key = raw.to_lowercase();
        if !seen.insert(key) {
            continue;
        }
        let kind = classify_model_input(&raw);
        tokens.push(CisParsedModelToken {
            index: tokens.len(),
            raw,
            kind: kind.as_str().to_string(),
        });
    }
    let unique_count = tokens.len();
    CisParseModelsResponse {
        tokens,
        token_count,
        unique_count,
        duplicate_count: token_count.saturating_sub(unique_count),
        limit,
        exceeds_limit: unique_count > limit,
    }
}

pub fn parse_payload(payload: CisParseModelsPayload) -> CisParseModelsResponse {
    parse_model_input(&payload.text, MODEL_BATCH_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_lcsc_mpn_and_spec_descriptions() {
        for model in [
            "STM32G030F6P6TR",
            "RC0603FR-0747KL",
            "SI2302CDS-T1-GE3",
            "X6511WV-04I-C60D48",
            "SMAJ5.0A",
            "BZT52C5V1",
            "1N4148",
            "2N7002",
            "0402WGF1002TCE",
            "SH-141203",
        ] {
            assert_eq!(
                classify_model_input(model),
                ModelInputKind::Mpn,
                "expected MPN: {model}"
            );
        }
        for code in ["C529330", "c14663", "C1", "C1466"] {
            assert_eq!(
                classify_model_input(code),
                ModelInputKind::LcscCode,
                "expected LCSC code: {code}"
            );
        }
        for spec in [
            "10kΩ 1% 0603",
            "100nF",
            "4.7uF",
            "5.1V",
            "10uH",
            "4R7",
            "0603",
            "R0603",
            "C0603",
            "C0402",
            "SOT-23",
            "SOD-123",
            "TSSOP-20",
            "HC-49S",
            "PDIP-8",
            "LL-34",
            "0.1%",
            "电阻 10k",
            "10k",
            "10K",
            "4K7",
            "100NF",
            "10UF",
            "3V3",
            "10V",
            "10KΩ",
        ] {
            assert_eq!(
                classify_model_input(spec),
                ModelInputKind::SpecDescription,
                "expected spec: {spec}"
            );
        }
    }

    #[test]
    fn splits_trims_deduplicates_and_keeps_first_raw_value() {
        let response = parse_model_input(
            "STM32G030F6P6TR\n stm32g030f6p6tr, C529330；RC0603FR-0747KL; 10kΩ 1% 0603\r\n\t\r\n",
            10,
        );
        assert_eq!(response.token_count, 5);
        assert_eq!(response.unique_count, 4);
        assert_eq!(response.duplicate_count, 1);
        assert!(!response.exceeds_limit);
        assert_eq!(response.tokens[0].raw, "STM32G030F6P6TR");
        assert_eq!(response.tokens[0].kind, "mpn");
        assert_eq!(response.tokens[1].raw, "C529330");
        assert_eq!(response.tokens[1].kind, "lcsc_code");
        assert_eq!(response.tokens[2].kind, "mpn");
        assert_eq!(response.tokens[3].kind, "spec_description");
    }

    #[test]
    fn flags_more_than_ten_unique_models_without_truncating() {
        let input = (0..11)
            .map(|index| format!("PART{index:04}"))
            .collect::<Vec<_>>()
            .join("\n");
        let response = parse_model_input(&input, 10);
        assert_eq!(response.tokens.len(), 11);
        assert_eq!(response.unique_count, 11);
        assert!(response.exceeds_limit);
        assert_eq!(response.limit, 10);
    }
}
