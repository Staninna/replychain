pub fn truthy(s: &str) -> bool {
    let t = s.trim();
    !(t.is_empty() || t == "false" || t == "0")
}

pub fn unquote(s: &str) -> Option<String> {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        Some(t[1..t.len() - 1].to_string())
    } else {
        None
    }
}

pub fn encode_cstring(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'\\' => out.push_str("\\5C"),
            b'\"' => out.push_str("\\22"),
            b'\n' => out.push_str("\\0A"),
            32..=126 => out.push(b as char),
            other => out.push_str(&format!("\\{:02X}", other)),
        }
    }
    out
}

