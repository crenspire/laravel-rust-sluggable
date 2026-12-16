//! The package's errors.

use laravel::errors::Status;

/// The source columns hold no letters or digits to make a slug from, such as a title of only
/// punctuation. It renders as a `422`, since the input that fills the columns is invalid.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
#[error("The {} of the {model} hold no letters or digits to make a slug from.", .columns.join(" and "))]
#[status(422)]
pub struct EmptySlug {
    /// The model's name, such as `Post`.
    pub model: &'static str,
    /// The columns the slug is made from.
    pub columns: Vec<&'static str>,
}
