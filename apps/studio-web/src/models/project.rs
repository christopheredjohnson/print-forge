use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

/// A Studio project. The editor owns `document`; the server only needs it to
/// be an object with a string `name`, which it keeps in its own column (with
/// `kind`) so the project list doesn't load every document.
#[model]
pub struct Project {
    pub id: String,
    pub name: String,
    pub kind: Option<String>,
    pub document: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Project {
    /// Project ids come from the editor and name upload directories, so they
    /// are short and never contain path separators.
    pub fn is_valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 64
            && id
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
    }

    /// `updated_at` as Unix milliseconds, the editor's timestamp format.
    pub fn updated_at_millis(&self) -> i64 {
        self.updated_at.as_millisecond()
    }
}
