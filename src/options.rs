//! A model's slug: where it comes from, where it goes, and how it's kept unique.

use std::fmt;
use std::sync::Arc;

use laravel::db::{Condition, IntoExpr, col};
use laravel::model::{Changes, Column, Draft, Model};

use crate::columns::TextColumn;
use crate::config::SluggableConfig;
use crate::error::EmptySlug;
use crate::slug::{Rules, unique};

type Generate = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// How one model's scope column narrows the uniqueness check.
struct ScopeColumn<M> {
    of_model: Arc<dyn Fn(&M) -> Condition + Send + Sync>,
    of_draft: Arc<dyn Fn(&Draft<M>) -> Condition + Send + Sync>,
}

impl<M> Clone for ScopeColumn<M> {
    fn clone(&self) -> Self {
        Self {
            of_model: Arc::clone(&self.of_model),
            of_draft: Arc::clone(&self.of_draft),
        }
    }
}

/// Describes one model's slug, and fills it from the model's hooks.
///
/// Settings left unset take [`SluggableConfig`]'s values.
///
/// ```no_run
/// use crenspire_sluggable::SlugOptions;
/// # use laravel::model::model;
/// # #[model] pub struct Post { pub id: i64, pub tenant_id: i64, pub title: String, pub slug: String }
///
/// fn slugs() -> SlugOptions<Post> {
///     SlugOptions::new(Post::slug)
///         .from(Post::title)
///         .scope(Post::tenant_id)
///         .on_update(true)
/// }
/// ```
#[must_use]
pub struct SlugOptions<M> {
    to: Arc<dyn TextColumnDyn<M>>,
    from: Vec<Arc<dyn TextColumnDyn<M>>>,
    scope: Vec<ScopeColumn<M>>,
    separator: Option<String>,
    max_length: Option<usize>,
    ascii: Option<bool>,
    on_update: bool,
    prevent_overwrite: bool,
    allow_duplicates: bool,
    suffix_start: u64,
    generate: Option<Generate>,
}

/// [`TextColumn`] without `Copy`, so the options can hold columns of both kinds.
trait TextColumnDyn<M>: Send + Sync {
    fn name(&self) -> &'static str;
    fn read(&self, model: &M) -> Option<String>;
    fn read_draft(&self, draft: &Draft<M>) -> Option<String>;
    fn write_draft(&self, draft: &mut Draft<M>, text: String);
    fn changed(&self, changes: &Changes<M>) -> bool;
}

impl<M, C: TextColumn<M>> TextColumnDyn<M> for C {
    fn name(&self) -> &'static str {
        TextColumn::name(self)
    }

    fn read(&self, model: &M) -> Option<String> {
        TextColumn::read(self, model)
    }

    fn read_draft(&self, draft: &Draft<M>) -> Option<String> {
        TextColumn::read_draft(self, draft)
    }

    fn write_draft(&self, draft: &mut Draft<M>, text: String) {
        TextColumn::write_draft(self, draft, text);
    }

    fn changed(&self, changes: &Changes<M>) -> bool {
        TextColumn::changed(self, changes)
    }
}

impl<M: Model> SlugOptions<M> {
    /// Starts the options of a slug stored in `to`, a `String` or `Option<String>` column.
    pub fn new(to: impl TextColumn<M>) -> Self {
        Self {
            to: Arc::new(to),
            from: Vec::new(),
            scope: Vec::new(),
            separator: None,
            max_length: None,
            ascii: None,
            on_update: false,
            prevent_overwrite: false,
            allow_duplicates: false,
            suffix_start: 2,
            generate: None,
        }
    }

    /// Adds a column the slug is made from. Several columns are joined with spaces in the order
    /// they're added, so `first_name` then `last_name` gives `taylor-otwell`.
    pub fn from(mut self, column: impl TextColumn<M>) -> Self {
        self.from.push(Arc::new(column));
        self
    }

    /// Adds a column whose value scopes uniqueness, such as `tenant_id`: rows with different
    /// tenants may share a slug. A NULL value only collides with other NULLs.
    pub fn scope<T>(mut self, column: Column<M, T>) -> Self
    where
        T: IntoExpr + Clone + Send + Sync + 'static,
    {
        let name = column.name();
        self.scope.push(ScopeColumn {
            of_model: Arc::new(move |model: &M| col(name).eq(column.get(model).clone())),
            of_draft: Arc::new(move |draft: &Draft<M>| match draft.get(column) {
                Some(value) => col(name).eq(value.clone()),
                None => col(name).is_null(),
            }),
        });
        self
    }

    /// Sets the separator that joins the slug's words and its suffix.
    pub fn separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    /// Sets the most characters the slug may have, suffix included. `0` means no limit.
    pub const fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Sets whether the slug is transliterated to ASCII.
    pub const fn ascii(mut self, ascii: bool) -> Self {
        self.ascii = Some(ascii);
        self
    }

    /// Regenerates the slug when an update changes the source columns so the stored slug no
    /// longer matches them. Off by default, since links to a slug may already be shared.
    pub const fn on_update(mut self, on_update: bool) -> Self {
        self.on_update = on_update;
        self
    }

    /// Keeps a slug that is already set exactly as it is, without the uniqueness check.
    pub const fn prevent_overwrite(mut self, prevent: bool) -> Self {
        self.prevent_overwrite = prevent;
        self
    }

    /// Skips the uniqueness check, so two rows may share a slug.
    pub const fn allow_duplicates(mut self, allow: bool) -> Self {
        self.allow_duplicates = allow;
        self
    }

    /// Sets the first number appended to a slug that is taken. It is `2` unless set.
    pub const fn suffix_start(mut self, start: u64) -> Self {
        self.suffix_start = start;
        self
    }

    /// Replaces `Str::slug_with`, for example to transliterate a language `Str::ascii` doesn't
    /// cover. The function receives the joined source text and the separator; its result is still
    /// truncated and made unique.
    pub fn generate(mut self, generate: impl Fn(&str, &str) -> String + Send + Sync + 'static) -> Self {
        self.generate = Some(Arc::new(generate));
        self
    }

    /// Fills the slug of a model about to be created. Call it from `Hooks::creating`.
    ///
    /// A slug set by hand is kept and made unique, or kept exactly as it is with
    /// [`prevent_overwrite`](Self::prevent_overwrite). Otherwise the slug is made from the source
    /// columns, with `-2`, `-3`, and so on appended until no other row in the scope holds it.
    ///
    /// # Errors
    ///
    /// Returns [`EmptySlug`] when the source columns hold no letters or digits, and an error
    /// when the uniqueness query fails.
    pub async fn fill(&self, draft: &mut Draft<M>) -> laravel::Result<()> {
        let rules = self.rules();
        let scope: Vec<Condition> = self.scope.iter().map(|scope| (scope.of_draft)(draft)).collect();

        if let Some(slug) = self.to.read_draft(draft).filter(|slug| !slug.is_empty()) {
            if self.prevent_overwrite || self.allow_duplicates {
                return Ok(());
            }
            let slug = unique::<M>(
                &rules,
                self.to.name(),
                &rules.truncate(&slug, rules.max_length),
                scope,
                None,
            )
            .await?;
            self.to.write_draft(draft, slug);

            return Ok(());
        }

        let text = join(self.from.iter().map(|column| column.read_draft(draft)));
        let base = self.base(&rules, &text)?;
        let slug = if self.allow_duplicates {
            base
        } else {
            unique::<M>(&rules, self.to.name(), &base, scope, None).await?
        };
        self.to.write_draft(draft, slug);

        Ok(())
    }

    /// Returns the slug an update should store, or `None` to keep the model's slug as it is. Call
    /// it from `Hooks::updating` and assign the result to the slug field.
    ///
    /// When the update changes the slug itself, the new slug is made unique (or kept as it is with
    /// [`prevent_overwrite`](Self::prevent_overwrite)). With [`on_update`](Self::on_update), an
    /// update of a source column that leaves the slug no longer matching the sources gets a fresh
    /// slug.
    ///
    /// # Errors
    ///
    /// Returns [`EmptySlug`] when the source columns hold no letters or digits, and an error
    /// when the uniqueness query fails.
    pub async fn refresh(&self, model: &M, changes: &Changes<M>) -> laravel::Result<Option<String>> {
        let rules = self.rules();
        let current = self.to.read(model).unwrap_or_default();
        let key = M::META.key.get(model).clone();
        let scope = || {
            self.scope
                .iter()
                .map(|scope| (scope.of_model)(model))
                .collect::<Vec<_>>()
        };

        if self.to.changed(changes) {
            if self.prevent_overwrite || self.allow_duplicates || current.is_empty() {
                return Ok(None);
            }
            let slug = unique::<M>(
                &rules,
                self.to.name(),
                &rules.truncate(&current, rules.max_length),
                scope(),
                Some(key),
            )
            .await?;

            return Ok((slug != current).then_some(slug));
        }

        let sources_changed = self.from.iter().any(|column| column.changed(changes));
        if !self.on_update || !sources_changed || self.prevent_overwrite && !current.is_empty() {
            return Ok(None);
        }

        self.fresh(&rules, model, &current, scope(), key).await
    }

    /// Returns a fresh slug for `model` from its source columns, or `None` when its slug already
    /// matches them, whatever [`on_update`](Self::on_update) says. Save the result yourself, for
    /// example to backfill rows that existed before the model was sluggable.
    ///
    /// # Errors
    ///
    /// Returns [`EmptySlug`] when the source columns hold no letters or digits, and an error
    /// when the uniqueness query fails.
    pub async fn regenerate(&self, model: &M) -> laravel::Result<Option<String>> {
        let rules = self.rules();
        let current = self.to.read(model).unwrap_or_default();
        let scope = self.scope.iter().map(|scope| (scope.of_model)(model)).collect();

        self.fresh(&rules, model, &current, scope, M::META.key.get(model).clone())
            .await
    }

    async fn fresh(
        &self,
        rules: &Rules,
        model: &M,
        current: &str,
        scope: Vec<Condition>,
        key: M::Key,
    ) -> laravel::Result<Option<String>> {
        let text = join(self.from.iter().map(|column| column.read(model)));
        let base = self.base(rules, &text)?;
        if rules.matches(current, &base) {
            return Ok(None);
        }
        let slug = if self.allow_duplicates {
            base
        } else {
            unique::<M>(rules, self.to.name(), &base, scope, Some(key)).await?
        };

        Ok(Some(slug))
    }

    fn base(&self, rules: &Rules, text: &str) -> laravel::Result<String> {
        let base = rules.slugify(text, self.generate.as_deref());
        if base.is_empty() {
            return Err(EmptySlug {
                model: M::META.name,
                columns: self.from.iter().map(|column| column.name()).collect(),
            }
            .into());
        }

        Ok(base)
    }

    fn rules(&self) -> Rules {
        let config = SluggableConfig::current();

        Rules {
            separator: self.separator.clone().unwrap_or(config.separator),
            max_length: self.max_length.unwrap_or(config.max_length),
            ascii: self.ascii.unwrap_or(config.ascii),
            suffix_start: self.suffix_start,
        }
    }
}

impl<M> Clone for SlugOptions<M> {
    fn clone(&self) -> Self {
        Self {
            to: Arc::clone(&self.to),
            from: self.from.clone(),
            scope: self.scope.clone(),
            separator: self.separator.clone(),
            max_length: self.max_length,
            ascii: self.ascii,
            on_update: self.on_update,
            prevent_overwrite: self.prevent_overwrite,
            allow_duplicates: self.allow_duplicates,
            suffix_start: self.suffix_start,
            generate: self.generate.clone(),
        }
    }
}

impl<M> fmt::Debug for SlugOptions<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SlugOptions")
            .field("to", &self.to.name())
            .field(
                "from",
                &self.from.iter().map(|column| column.name()).collect::<Vec<_>>(),
            )
            .field("on_update", &self.on_update)
            .finish_non_exhaustive()
    }
}

/// Joins the non-blank source texts with spaces.
fn join(texts: impl Iterator<Item = Option<String>>) -> String {
    texts
        .flatten()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
