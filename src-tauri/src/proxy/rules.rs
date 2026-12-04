//! User rules: Mock (map local / rewrite) and Breakpoints. Matching is a simple
//! case-insensitive wildcard: `*` = anything. A pattern without `*` matches as "URL contains".

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuleKind {
    Mock,
    Breakpoint,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub enabled: bool,
    pub kind: RuleKind,
    pub pattern: String,
    /// Empty = any method.
    pub method: String,
    // --- mock ---
    pub status: u16,
    pub content_type: String,
    /// Extra headers, one `Name: value` per line.
    pub headers: String,
    pub body: String,
    /// If set, the body is read from this local file on every hit (Map Local).
    pub file: String,
    // --- breakpoint ---
    pub on_request: bool,
    pub on_response: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            id: String::new(),
            enabled: true,
            kind: RuleKind::Mock,
            pattern: String::new(),
            method: String::new(),
            status: 200,
            content_type: "application/json".into(),
            headers: String::new(),
            body: String::new(),
            file: String::new(),
            on_request: true,
            on_response: true,
        }
    }
}

impl Rule {
    pub fn matches(&self, method: &str, url: &str) -> bool {
        self.enabled
            && (self.method.is_empty() || self.method.eq_ignore_ascii_case(method))
            && url_matches(&self.pattern, url)
    }
}

pub fn url_matches(pattern: &str, url: &str) -> bool {
    let pat = pattern.trim();
    if pat.is_empty() {
        return false;
    }
    if !pat.contains('*') {
        return url.to_ascii_lowercase().contains(&pat.to_ascii_lowercase());
    }
    let no_scheme = url.split_once("://").map(|x| x.1).unwrap_or(url);
    glob(pat, url) || glob(pat, no_scheme)
}

/// Case-insensitive glob with `*` (any run of chars).
pub fn glob(pattern: &str, text: &str) -> bool {
    let p = pattern.as_bytes();
    let t = text.as_bytes();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] != b'*' && p[pi].eq_ignore_ascii_case(&t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

pub fn parse_header_lines(s: &str) -> Vec<(String, String)> {
    s.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            let k = k.trim();
            (!k.is_empty()).then(|| (k.to_string(), v.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching() {
        assert!(url_matches("api.example.com/users", "https://api.example.com/users/1"));
        assert!(url_matches("*.example.com/*", "https://api.example.com/x"));
        assert!(url_matches("https://*/v1/*", "https://a.b/v1/c"));
        assert!(!url_matches("*.example.com/*", "https://example.org/x"));
        assert!(glob("*.apple.com", "gs.apple.com"));
        assert!(!glob("*.apple.com", "apple.com.evil.io"));
    }
}
