//! The package's settings, read from `SLUGGABLE_*` environment variables.

use laravel::config::Section;

/// The package's configuration section: the defaults for every model's [`SlugOptions`].
///
/// An application may change the settings in code from `with_config`:
///
/// ```no_run
/// use crenspire_sluggable::SluggableConfig;
/// use laravel::Application;
///
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<SluggableConfig>().max_length = 80;
/// });
/// ```
///
/// [`SlugOptions`]: crate::SlugOptions
#[derive(Debug, Clone, Section)]
pub struct SluggableConfig {
    /// Joins the slug's words and its `-2` suffix.
    #[env("SLUGGABLE_SEPARATOR", default = "-")]
    pub separator: String,

    /// The most characters (not bytes) a slug may have, suffix included. `0` means no limit.
    #[env("SLUGGABLE_MAX_LENGTH", default = 250)]
    pub max_length: usize,

    /// Whether slugs are transliterated to ASCII with `Str::ascii`. Text without an ASCII form,
    /// such as Devanagari, keeps its own letters.
    #[env("SLUGGABLE_ASCII", default = true)]
    pub ascii: bool,
}

impl SluggableConfig {
    /// Returns the running application's settings, or the defaults when the provider isn't
    /// registered.
    pub(crate) fn current() -> Self {
        laravel::config().get::<Self>().cloned().unwrap_or_default()
    }

    /// Returns an error naming the variable to fix when the settings can't make slugs.
    pub(crate) fn check(&self) -> laravel::Result<()> {
        if self.separator.is_empty() {
            return Err(laravel::abort_with(
                500,
                "SLUGGABLE_SEPARATOR is empty: set it to a character such as - or _.",
            ));
        }
        if (1..8).contains(&self.max_length) {
            return Err(laravel::abort_with(
                500,
                format!(
                    "SLUGGABLE_MAX_LENGTH is {}, which leaves no room for a -2 suffix: set it to 8 or more, or 0 for no limit.",
                    self.max_length
                ),
            ));
        }

        Ok(())
    }
}
