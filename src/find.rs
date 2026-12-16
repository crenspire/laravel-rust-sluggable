//! Finding models by their slug.

use laravel::db::{self, col};
use laravel::model::{Model, ModelNotFound};

use crate::columns::TextColumn;

/// Returns the model whose slug in `column` is `slug`, or `None`.
///
/// ```no_run
/// # use laravel::model::model;
/// # #[model] pub struct Post { pub id: i64, pub slug: String }
/// # async fn example() -> laravel::Result<()> {
/// let post = crenspire_sluggable::find_by_slug(Post::slug, "hello-world").await?;
/// # Ok(()) }
/// ```
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn find_by_slug<M: Model>(column: impl TextColumn<M>, slug: &str) -> laravel::Result<Option<M>> {
    let mut query = db::table(M::META.table).filter(col(column.name()).eq(slug));
    if let Some(connection) = M::META.connection {
        query = query.connection(connection);
    }

    query.first::<M>().await
}

/// Returns the model whose slug in `column` is `slug`.
///
/// # Errors
///
/// Returns [`ModelNotFound`], which renders as a `404`, when no row has the slug, and an error
/// when the query fails.
pub async fn find_by_slug_or_fail<M: Model>(column: impl TextColumn<M>, slug: &str) -> laravel::Result<M> {
    find_by_slug(column, slug).await?.ok_or_else(|| {
        ModelNotFound {
            model: M::META.name,
            key: Some(slug.to_owned()),
        }
        .into()
    })
}
