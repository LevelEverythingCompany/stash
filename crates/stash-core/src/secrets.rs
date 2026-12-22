//! Secret masking (round 7, rule P): anything that looks like a password, key, private key
//! block or card number is replaced with `[hidden secret]` before an AI sees it.
//!
//! A small hand-written scanner (no new crates). It errs on the side of leaving ordinary notes
//! alone: dates, phone numbers, prices, version numbers and git commit hashes are never masked.

pub const HIDDEN_SECRET: &str = "[hidden secret]";

/// Replaces likely secrets with `[hidden secret]`. Returns the new text and how many were hidden.
pub fn mask_secrets(text: &str) -> (String, usize) {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    find_pem_blocks(text, &mut ranges);
    find_key_shaped_tokens(text, &mut ranges);
    find_keyword_values(text, &mut ranges);
    find_card_numbers(text, &mut ranges);
    if ranges.is_empty() {
        return (text.to_string(), 0);
    }
    ranges.sort();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in ranges {
        match merged.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    for (s, e) in &merged {
        out.push_str(&text[pos..*s]);
        out.push_str(HIDDEN_SECRET);
        pos = *e;
    }
    out.push_str(&text[pos..]);
    (out, merged.len())
}

/// True when the text contains anything `mask_secrets` would hide.
pub fn has_secrets(text: &str) -> bool {
    mask_secrets(text).1 > 0
}

fn find_pem_blocks(text: &str, out: &mut Vec<(usize, usize)>) {
    let mut from = 0;
    while let Some(rel) = text[from..].find("-----BEGIN ") {
        let start = from + rel;
        // A real header is one short line of capital letters and spaces, such as "RSA PRIVATE KEY" between the dashes.
        let label_start = start + 11;
        let header_end = match text[label_start..].find("-----") {
            Some(i) => label_start + i + 5,
            None => break,
        };
        let label = &text[label_start..header_end - 5];
        let valid = label.len() <= 40 && label.chars().all(|c| c.is_ascii_uppercase() || c == ' ');
        if !valid || !label.contains("PRIVATE KEY") {
            from = label_start;
            continue;
        }
        let end = match text[header_end..].find("-----END ") {
            Some(i) => {
                let end_start = header_end + i;
                match text[end_start + 9..].find("-----") {
                    Some(j) => end_start + 9 + j + 5,
                    None => text.len(),
                }
            }
            None => text.len(),
        };
        out.push((start, end));
        from = end;
    }
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '+' | '=')
}

/// Maximal runs of token characters, with trailing sentence punctuation trimmed.
fn tokens(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if is_token_char(c) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            out.push((s, &text[s..i]));
        }
    }
    if let Some(s) = start {
        out.push((s, &text[s..]));
    }
    out.into_iter()
        .map(|(s, t)| (s, t.trim_end_matches(['.', ',', '/', '='])))
        .filter(|(_, t)| !t.is_empty())
        .collect()
}

fn key_shaped(t: &str) -> bool {
    // The key's own characters must start the rest of the word; anything stuck on after them
    // (for example "=4111") is hidden along with it.
    let lead = |rest: &str, ok: fn(char) -> bool| rest.chars().take_while(|c| ok(*c)).count();
    let body_ok = |rest: &str, min: usize| lead(rest, |c| c.is_ascii_alphanumeric() || c == '_' || c == '-') >= min;
    if let Some(rest) = t.strip_prefix("sk-") {
        return body_ok(rest, 20);
    }
    for p in ["sk_live_", "sk_test_", "rk_live_", "pk_live_"] {
        if let Some(rest) = t.strip_prefix(p) {
            return body_ok(rest, 16);
        }
    }
    for p in ["AKIA", "ASIA"] {
        if let Some(rest) = t.strip_prefix(p) {
            return lead(rest, |c| c.is_ascii_uppercase() || c.is_ascii_digit()) == 16;
        }
    }
    for p in ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"] {
        if let Some(rest) = t.strip_prefix(p) {
            return body_ok(rest, 20);
        }
    }
    for p in ["xoxb-", "xoxp-", "xoxa-", "xoxr-", "xoxs-"] {
        if let Some(rest) = t.strip_prefix(p) {
            return body_ok(rest, 10);
        }
    }
    if let Some(rest) = t.strip_prefix("AIza") {
        return body_ok(rest, 30);
    }
    if t.starts_with("eyJ") {
        let parts: Vec<&str> = t.split('.').collect();
        return parts.len() == 3 && parts.iter().all(|p| p.len() >= 10);
    }
    false
}

fn find_key_shaped_tokens(text: &str, out: &mut Vec<(usize, usize)>) {
    for (s, t) in tokens(text) {
        if key_shaped(t) {
            out.push((s, s + t.len()));
        }
    }
}

const SECRET_WORDS: &[&str] = &[
    "password", "passwd", "passcode", "passphrase", "pin", "pin code", "api key", "api_key", "apikey",
    "token", "secret", "access key", "secret key", "private key", "door code", "alarm code", "safe code",
    "lock code", "wifi key", "recovery code", "backup code", "padlock code", "gate code", "garage code",
    "combination",
];

fn word_boundary_before(lower: &[u8], i: usize) -> bool {
    i == 0 || !lower[i - 1].is_ascii_alphanumeric()
}

fn looks_secret_after_is(value: &str) -> bool {
    let has_digit = value.chars().any(|c| c.is_ascii_digit());
    let has_symbol = value.chars().any(|c| !c.is_alphanumeric());
    let mixed = value.chars().any(|c| c.is_ascii_uppercase()) && value.chars().skip(1).any(|c| c.is_ascii_uppercase());
    has_digit || has_symbol || mixed
}

fn find_keyword_values(text: &str, out: &mut Vec<(usize, usize)>) {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for word in SECRET_WORDS {
        let mut from = 0;
        while let Some(rel) = lower[from..].find(word) {
            let i = from + rel;
            from = i + word.len();
            let end_word = i + word.len();
            if !word_boundary_before(bytes, i) {
                continue;
            }
            // Allow a plural/simple suffix ("passwords", "tokens") only before a colon/equals.
            let mut j = end_word;
            if j < bytes.len() && bytes[j] == b's' {
                j += 1;
            }
            if j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                continue;
            }
            // Separator: ':' / '=' (always), or " is " / " was " (only for secret-looking values).
            let rest = &lower[j..];
            let trimmed = rest.trim_start_matches([' ', '\t']);
            let mut k = j + (rest.len() - trimmed.len());
            let (skip, strict) = if trimmed.starts_with(':') || trimmed.starts_with('=') {
                (1, true)
            } else if trimmed.starts_with("is ") {
                (3, false)
            } else if trimmed.starts_with("was ") {
                (4, false)
            } else {
                continue;
            };
            k += skip;
            while k < bytes.len() && (bytes[k] == b' ' || bytes[k] == b'\t' || bytes[k] == b'"' || bytes[k] == b'\'' || bytes[k] == b'`') {
                k += 1;
            }
            if k >= bytes.len() || !text.is_char_boundary(k) {
                continue;
            }
            let value_len = text[k..]
                .char_indices()
                .find(|(_, c)| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ',' | ';' | ')'))
                .map(|(n, _)| n)
                .unwrap_or(text.len() - k);
            let value = text[k..k + value_len].trim_end_matches(['.', '!', '?', ':']);
            if value.chars().count() < 3 {
                continue;
            }
            if !strict && !looks_secret_after_is(value) {
                continue;
            }
            // Already hidden: the placeholder itself is never a secret.
            if text[k..].starts_with(HIDDEN_SECRET) {
                continue;
            }
            out.push((k, k + value.len()));
        }
    }
}

fn luhn_ok(digits: &[u8]) -> bool {
    let mut sum = 0u32;
    for (n, d) in digits.iter().rev().enumerate() {
        let mut v = (*d - b'0') as u32;
        if n % 2 == 1 {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
    }
    sum.is_multiple_of(10)
}

/// Length of a `YYYY-MM-DD` date (years 1900–2099) at the start of `b`, if there is one.
fn iso_date_len(b: &[u8]) -> Option<usize> {
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    if b.len() > 10 && b[10].is_ascii_digit() {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        let part = &b[r];
        if part.iter().all(u8::is_ascii_digit) {
            std::str::from_utf8(part).ok()?.parse().ok()
        } else {
            None
        }
    };
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    ((1900..=2099).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then_some(10)
}

fn find_card_numbers(text: &str, out: &mut Vec<(usize, usize)>) {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let starts_group = b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_alphanumeric()));
        if !starts_group {
            i += 1;
            continue;
        }
        // A date such as "2026-11-02" (often followed by a time in a file name) is not part of a
        // card number: step over it so "2026-11-02 1503 0316" is never read as one.
        if let Some(len) = iso_date_len(&b[i..]) {
            i += len;
            continue;
        }
        // Digits with single spaces or dashes between groups.
        let start = i;
        let mut digits = Vec::new();
        let mut j = i;
        let mut last_digit_end = i;
        while j < b.len() {
            if b[j].is_ascii_digit() {
                digits.push(b[j]);
                j += 1;
                last_digit_end = j;
            } else if (b[j] == b' ' || b[j] == b'-') && j + 1 < b.len() && b[j + 1].is_ascii_digit() && j > start && b[j - 1].is_ascii_digit() {
                j += 1;
            } else {
                break;
            }
            if digits.len() > 19 {
                break;
            }
        }
        let ends_clean = last_digit_end >= b.len() || !b[last_digit_end].is_ascii_alphanumeric();
        if ends_clean && (13..=19).contains(&digits.len()) && luhn_ok(&digits) {
            out.push((start, last_digit_end));
        }
        i = last_digit_end.max(i + 1);
    }
}

/// Masks every string inside a JSON value, in place. Returns how many secrets were hidden.
pub fn mask_secrets_in_json(value: &mut serde_json::Value) -> usize {
    match value {
        serde_json::Value::String(s) => {
            let (masked, n) = mask_secrets(s);
            if n > 0 {
                *s = masked;
            }
            n
        }
        serde_json::Value::Array(items) => items.iter_mut().map(mask_secrets_in_json).sum(),
        serde_json::Value::Object(map) => map.values_mut().map(mask_secrets_in_json).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fake keys are built from pieces so no key-shaped text sits in the source (the repo's
    // secret guard would rightly refuse it).
    fn fake_openai() -> String {
        format!("{}{}", "sk-", "proj-Fake0Fake1Fake2Fake3Fake4")
    }
    fn fake_aws() -> String {
        format!("{}{}", "AKIA", "FAKE0FAKE1FAKE23")
    }

    #[test]
    fn hides_key_shapes_and_keyword_values() {
        let text = format!("Key {} and id {} here.", fake_openai(), fake_aws());
        let (m, n) = mask_secrets(&text);
        assert_eq!(n, 2, "{m}");
        assert_eq!(m, "Key [hidden secret] and id [hidden secret] here.");

        let (m, _) = mask_secrets("Shed wifi password: Blue-Heron-77 and more.");
        assert_eq!(m, "Shed wifi password: [hidden secret] and more.");
        let (m, _) = mask_secrets("The pin is 4821.");
        assert_eq!(m, "The pin is [hidden secret].");
        let (m, n) = mask_secrets("The secret is out. Change the password soon. Spinach pin-up.");
        assert_eq!(n, 0, "{m}");
    }

    #[test]
    fn hides_private_key_blocks_and_cards_only() {
        let pem = format!("A\n{}{}\nMIIEvQIBADANBg\n{}{}\nB", "-----BEGIN ", "PRIVATE KEY-----", "-----END ", "PRIVATE KEY-----");
        let (m, n) = mask_secrets(&pem);
        assert_eq!(n, 1);
        assert_eq!(m, "A\n[hidden secret]\nB");

        let (m, _) = mask_secrets("Card 4111 1111 1111 1111. Order 4111111111111112.");
        assert_eq!(m, "Card [hidden secret]. Order 4111111111111112.");
    }

    #[test]
    fn dates_and_times_in_file_names_are_not_cards() {
        // Shaped like a real note file name: a date, then a time and a counter.
        for name in ["2026-11-02 1503 0316.md", "Notes/2026-11-02 1503 0316 plan.md", "2025-01-15-0930-1200"] {
            let (m, n) = mask_secrets(name);
            assert_eq!((m.as_str(), n), (name, 0), "{name}");
        }
        // A real-looking card next to a date is still hidden.
        let (m, _) = mask_secrets("Paid 2026-11-02 with 4111 1111 1111 1111.");
        assert_eq!(m, "Paid 2026-11-02 with [hidden secret].");
    }

    #[test]
    fn a_header_split_by_other_text_is_not_a_key() {
        let text = format!("{}notes [x] and {}", "-----BEGIN ", "PRIVATE KEY----- more words");
        assert_eq!(mask_secrets(&text).1, 0);
        let (m, _) = mask_secrets("Shed padlock code: 4417, gate code is 2290 and the combination is 12-34-56.");
        assert_eq!(m, "Shed padlock code: [hidden secret], gate code is [hidden secret] and the combination is [hidden secret].");
        assert_eq!(mask_secrets("A good combination of colours. The gate code changes in May.").1, 0);
        let (m, _) = mask_secrets("password: [Owl-42]");
        assert_eq!(m, "password: [hidden secret]");
        let (m, n) = mask_secrets("password: [hidden secret]");
        assert_eq!((m.as_str(), n), ("password: [hidden secret]", 0));
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        let text = "Commit 4f2a9c1e8b7d6a5f4e3d2c1b0a9f8e7d6c5b4a39 shipped v2.4.1 on 3 March 2026. Call 07700 900123. 1,250 pounds. sk-short";
        assert_eq!(mask_secrets(text).1, 0);
        assert_eq!(mask_secrets("été naïve 記憶 password: ").1, 0);
    }

    #[test]
    fn masks_inside_json() {
        let mut v = serde_json::json!({"a": ["x", format!("token = {}", "abc123XYZ")], "b": 3});
        assert_eq!(mask_secrets_in_json(&mut v), 1);
        assert_eq!(v["a"][1], "token = [hidden secret]");
    }
}
