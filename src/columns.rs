//! Text columns that a slug is made from or stored in.

use laravel::model::{Changes, Column, Draft};

/// A text column of model `M`: a `String` or an `Option<String>` column, such as `Post::title`.
///
/// [`SlugOptions`](crate::SlugOptions) takes these for the columns a slug is made from and the
/// column that holds it.
pub trait TextColumn<M>: Copy + Send + Sync + 'static {
    /// Returns the column's name.
    fn name(&self) -> &'static str;

    /// Returns the model's text in the column, or `None` for NULL.
    fn read(&self, model: &M) -> Option<String>;

    /// Returns the text a create is about to insert into the column, or `None` when it sets none.
    fn read_draft(&self, draft: &Draft<M>) -> Option<String>;

    /// Sets the text a create inserts into the column.
    fn write_draft(&self, draft: &mut Draft<M>, text: String);

    /// Returns whether an update changes the column.
    fn changed(&self, changes: &Changes<M>) -> bool;
}

impl<M: 'static> TextColumn<M> for Column<M, String> {
    fn name(&self) -> &'static str {
        Column::name(self)
    }

    fn read(&self, model: &M) -> Option<String> {
        Some(self.get(model).clone())
    }

    fn read_draft(&self, draft: &Draft<M>) -> Option<String> {
        draft.get(*self).cloned()
    }

    fn write_draft(&self, draft: &mut Draft<M>, text: String) {
        draft.set(*self, text);
    }

    fn changed(&self, changes: &Changes<M>) -> bool {
        changes.has(*self)
    }
}

impl<M: 'static> TextColumn<M> for Column<M, Option<String>> {
    fn name(&self) -> &'static str {
        Column::name(self)
    }

    fn read(&self, model: &M) -> Option<String> {
        self.get(model).clone()
    }

    fn read_draft(&self, draft: &Draft<M>) -> Option<String> {
        draft.get(*self).cloned().flatten()
    }

    fn write_draft(&self, draft: &mut Draft<M>, text: String) {
        draft.set(*self, Some(text));
    }

    fn changed(&self, changes: &Changes<M>) -> bool {
        changes.has(*self)
    }
}
