//! Unique URL slugs for [Laravel Rust](https://github.com/laravel/rust-framework) models, in the
//! spirit of `spatie/laravel-sluggable`.
//!
//! Register the provider in `src/app.rs`:
//!
//! ```no_run
//! use laravel::Application;
//!
//! Application::configure().with_providers(|providers| {
//!     providers.add(crenspire_sluggable::SluggableServiceProvider);
//! });
//! ```
//!
//! Then describe the model's slug with [`SlugOptions`] and call it from the model's hooks:
//!
//! ```no_run
//! use crenspire_sluggable::SlugOptions;
//! use laravel::model::{Changes, Draft, Hooks, model};
//!
//! #[model(hooks)]
//! pub struct Post {
//!     pub id: i64,
//!     pub title: String,
//!     pub slug: String,
//! }
//!
//! impl Post {
//!     fn slugs() -> SlugOptions<Self> {
//!         SlugOptions::new(Post::slug).from(Post::title)
//!     }
//! }
//!
//! impl Hooks for Post {
//!     async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
//!         Self::slugs().fill(draft).await
//!     }
//!
//!     async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
//!         if let Some(slug) = Self::slugs().refresh(self, changes).await? {
//!             self.slug = slug;
//!         }
//!         Ok(())
//!     }
//! }
//! ```
//!
//! # Configuration
//!
//! [`SluggableConfig`] reads these environment variables, the defaults for every model:
//!
//! | Variable | Default | Meaning |
//! | --- | --- | --- |
//! | `SLUGGABLE_SEPARATOR` | `-` | Joins the slug's words and its `-2` suffix. |
//! | `SLUGGABLE_MAX_LENGTH` | `250` | Most characters in a slug, suffix included. `0` means no limit. |
//! | `SLUGGABLE_ASCII` | `true` | Transliterate with `Str::ascii`, so `Café` becomes `cafe`. |
//!
//! The package targets Laravel Rust 0.3, which is in beta, and may need changes when the framework
//! releases breaking changes.

#![warn(missing_docs)]

mod columns;
mod config;
mod error;
mod find;
mod options;
mod slug;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

pub use self::columns::TextColumn;
pub use self::config::SluggableConfig;
pub use self::error::EmptySlug;
pub use self::find::{find_by_slug, find_by_slug_or_fail};
pub use self::options::SlugOptions;

/// The package's service provider. Register it in `src/app.rs` with `with_providers`.
///
/// It reads [`SluggableConfig`] from the environment, and refuses to boot with a maximum length
/// that leaves no room for a `-2` suffix.
#[derive(Debug, Clone, Copy, Default)]
pub struct SluggableServiceProvider;

impl ServiceProvider for SluggableServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, _app: &mut Registrar) {}

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config().section::<SluggableConfig>().check()
    }
}
