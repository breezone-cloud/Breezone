//! A row of a table of another box, whatever it was stored in: every value as text, those absent (a
//! column an older version did not have, a null) as nothing.

use std::collections::HashMap;

use serde_json::Value;
use zeroize::Zeroize;

/// Rows read of a table: far more than any home has.
pub const MAX_ROWS: usize = 200_000;
/// A value (the settings of a device, a scene): longer, it is left out.
pub const MAX_VALUE: usize = 1024 * 1024;

/// It may hold a secret: wiped when dropped, never printed.
#[derive(Default)]
pub struct Row(HashMap<String, String>);

impl Row {
    pub fn new(values: impl IntoIterator<Item = (String, String)>) -> Self {
        Row(values.into_iter().collect())
    }

    /// Empty when there is none.
    pub fn text(&self, column: &str) -> &str {
        self.0.get(column).map_or("", |v| v.trim())
    }

    pub fn some(&self, column: &str) -> Option<String> {
        Some(self.text(column)).filter(|v| !v.is_empty()).map(str::to_string)
    }

    pub fn number(&self, column: &str) -> Option<f64> {
        self.text(column).parse().ok().filter(|n: &f64| n.is_finite())
    }

    pub fn int(&self, column: &str) -> i64 {
        self.number(column).map_or(0, |n| n as i64)
    }

    /// A yes/no; `missing` when the column says nothing.
    pub fn flag(&self, column: &str, missing: bool) -> bool {
        match self.text(column) {
            "" => missing,
            v => !matches!(v, "0" | "false"),
        }
    }

    pub fn json(&self, column: &str) -> Value {
        serde_json::from_str(self.text(column)).unwrap_or(Value::Null)
    }
}

impl Drop for Row {
    fn drop(&mut self) {
        self.0.values_mut().for_each(Zeroize::zeroize);
    }
}
