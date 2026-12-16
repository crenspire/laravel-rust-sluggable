//! Making slugs from text, and making them unique.

use std::collections::HashSet;

use laravel::db::{self, Condition, col};
use laravel::model::Model;
use laravel::str::Str;

/// The resolved settings for one slug.
pub(crate) struct Rules {
    pub(crate) separator: String,
    pub(crate) max_length: usize,
    pub(crate) ascii: bool,
    pub(crate) suffix_start: u64,
}

impl Rules {
    /// Turns the source text into a slug that fits the maximum length.
    pub(crate) fn slugify(
        &self,
        text: &str,
        generate: Option<&(dyn Fn(&str, &str) -> String + Send + Sync)>,
    ) -> String {
        let slug = match generate {
            Some(generate) => generate(text, &self.separator),
            None if self.ascii => {
                let ascii = text.ascii().slug_with(&self.separator);
                // `Str::ascii` drops scripts it has no table for, such as Devanagari, so keep the
                // original letters instead.
                if ascii.is_empty() {
                    text.slug_with(&self.separator)
                } else {
                    ascii
                }
            }
            None => text.slug_with(&self.separator),
        };

        self.truncate(&slug, self.max_length)
    }

    /// Shortens `slug` to at most `length` characters without a separator at its end. `0` means
    /// no limit.
    pub(crate) fn truncate(&self, slug: &str, length: usize) -> String {
        if length == 0 || slug.chars().count() <= length {
            return slug.to_owned();
        }
        let short: String = slug.chars().take(length).collect();

        short.trim_end_matches(self.separator.as_str()).to_owned()
    }

    /// Returns `base` with the suffix `n`, shortening `base` so the result fits.
    fn with_suffix(&self, base: &str, n: u64) -> String {
        let suffix = format!("{}{n}", self.separator);
        let base = if self.max_length > 0 {
            self.truncate(base, self.max_length.saturating_sub(suffix.chars().count()))
        } else {
            base.to_owned()
        };

        base + &suffix
    }

    /// Returns whether `slug` is `base`, or `base` with a numeric suffix.
    pub(crate) fn matches(&self, slug: &str, base: &str) -> bool {
        if slug == base {
            return true;
        }
        slug.strip_prefix(base)
            .and_then(|rest| rest.strip_prefix(self.separator.as_str()))
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    }
}

/// Returns `base`, or `base` with the lowest free suffix, so that no other row of `M` in the scope
/// holds it in `column`. `exclude` is the key of the row being updated.
pub(crate) async fn unique<M: Model>(
    rules: &Rules,
    column: &'static str,
    base: &str,
    scope: Vec<Condition>,
    exclude: Option<M::Key>,
) -> laravel::Result<String> {
    // Every candidate starts with the prefix while the suffix is under 6 digits, so one query
    // reads every slug that could collide.
    let prefix = if rules.max_length > 0 {
        rules.truncate(
            base,
            rules.max_length.saturating_sub(rules.separator.chars().count() + 6),
        )
    } else {
        base.to_owned()
    };

    let mut query = db::table(M::META.table).filter(col(column).starts_with(&prefix));
    for condition in scope {
        query = query.filter(condition);
    }
    if let Some(key) = exclude {
        query = query.filter(col(M::META.key.name()).ne(key));
    }
    if let Some(connection) = M::META.connection {
        query = query.connection(connection);
    }
    let taken: HashSet<String> = query.pluck::<String>(column).await?.into_iter().collect();

    if !taken.contains(base) {
        return Ok(base.to_owned());
    }
    (rules.suffix_start..rules.suffix_start.saturating_add(100_000))
        .map(|n| rules.with_suffix(base, n))
        .find(|candidate| !taken.contains(candidate))
        .ok_or_else(|| laravel::abort_with(500, format!("Every suffix of the slug {base} is taken.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(max_length: usize) -> Rules {
        Rules {
            separator: "-".into(),
            max_length,
            ascii: true,
            suffix_start: 2,
        }
    }

    #[test]
    fn suffixes_fit_the_maximum_length() {
        let rules = rules(12);

        assert_eq!(rules.with_suffix("zoe-angstrom", 2), "zoe-angstr-2");
        assert_eq!(rules.truncate("hello-world-again", 12), "hello-world");
    }

    #[test]
    fn suffixed_slugs_match_their_base() {
        let rules = rules(0);

        assert!(rules.matches("hello", "hello"));
        assert!(rules.matches("hello-12", "hello"));
        assert!(!rules.matches("hello-world", "hello"));
        assert!(!rules.matches("hello-", "hello"));
    }
}
