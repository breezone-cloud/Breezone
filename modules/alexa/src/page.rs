//! What the sign-in reads in the pages of Amazon: their forms, no more.

use std::collections::BTreeMap;

pub type Tag = BTreeMap<String, String>;

fn unescape(s: &str) -> String {
    // `&amp;` last: what it gives is not read again.
    [("&quot;", "\""), ("&#34;", "\""), ("&#39;", "'"), ("&#x27;", "'"), ("&#x2F;", "/"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")]
        .iter()
        .fold(s.to_string(), |s, (from, to)| s.replace(from, to))
}

/// The attributes of a tag, from what follows its name; and what follows the tag.
fn attributes(mut s: &str) -> (Tag, &str) {
    let mut out = Tag::new();
    loop {
        s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if s.is_empty() {
            return (out, s);
        }
        if let Some(rest) = s.strip_prefix('>') {
            return (out, rest);
        }
        let end = s.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/')).unwrap_or(s.len());
        // A stray « = »: one character at least is read.
        let end = if end == 0 { 1 } else { end };
        let name = s[..end].to_ascii_lowercase();
        s = s[end..].trim_start();
        let mut value = "";
        if let Some(rest) = s.strip_prefix('=') {
            let rest = rest.trim_start();
            let (v, after) = match rest.chars().next() {
                Some(q @ ('"' | '\'')) => rest[1..].split_once(q).unwrap_or((&rest[1..], "")),
                _ => rest.split_at(rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len())),
            };
            value = v;
            s = after;
        }
        out.entry(name).or_insert_with(|| unescape(value));
    }
}

/// Each tag of this name: its attributes, and what follows it.
fn tags<'a>(html: &'a str, name: &str) -> Vec<(Tag, &'a str)> {
    let open = format!("<{name}");
    let mut out = vec![];
    let mut rest = html;
    while let Some(i) = rest.find(&open) {
        rest = &rest[i + open.len()..];
        if rest.starts_with(|c: char| c.is_whitespace() || matches!(c, '>' | '/')) {
            let (tag, after) = attributes(rest);
            out.push((tag, after));
            rest = after;
        }
    }
    out
}

/// The form of the sign-in: where it is sent and its inputs.
pub struct Form {
    pub action: String,
    inputs: Vec<Tag>,
}

impl Form {
    /// The one named `signIn` (the page of the start has one to register too), else the first.
    pub fn of(html: &str) -> Option<Self> {
        let forms = tags(html, "form");
        let (tag, after) = forms.iter().find(|(t, _)| t.get("name").is_some_and(|n| n == "signIn")).or(forms.first())?;
        let inside = after.split("</form").next()?;
        Some(Form { action: tag.get("action").cloned().unwrap_or_default(), inputs: tags(inside, "input").into_iter().map(|(t, _)| t).collect() })
    }

    pub fn asks(&self, name: &str) -> bool {
        self.inputs.iter().any(|i| i.get("name").is_some_and(|n| n == name) && i.get("type").is_none_or(|t| t != "hidden"))
    }

    pub fn hidden(&self) -> Tag {
        let hidden = self.inputs.iter().filter(|i| i.get("type").is_some_and(|t| t == "hidden"));
        hidden.filter_map(|i| Some((i.get("name").filter(|n| !n.is_empty())?.clone(), i.get("value").cloned().unwrap_or_default()))).collect()
    }
}

/// Amazon tells that something typed is refused.
pub fn refuses(html: &str) -> bool {
    ["auth-error-message-box", "auth-warning-message-box"].iter().any(|id| html.contains(&format!("id=\"{id}\"")))
}

/// A picture to read, which only a person can.
pub fn captcha(html: &str) -> bool {
    ["cvf-aamation-challenge-form", "auth-captcha-image"].iter().any(|id| html.contains(id))
}
