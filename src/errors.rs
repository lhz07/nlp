use std::borrow::Cow;

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("Tantivy error: {0}")]
    Tantivy(#[from] tantivy::TantivyError),
    #[error("IO error: {0}")]
    IO(#[from] std::io::Error),
    #[error("Json parse error: {0}")]
    JsonDe(#[from] serde_json::Error),
    #[error("Internal error: {0}")]
    Internal(Cow<'static, str>),
}

impl SearchError {
    pub fn internal<S: Into<Cow<'static, str>>>(s: S) -> Self {
        SearchError::Internal(s.into())
    }
}
