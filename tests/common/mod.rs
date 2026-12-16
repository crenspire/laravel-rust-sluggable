//! The test application: sluggable `Post` and `Author` models and their tables.

#![allow(dead_code, reason = "each test crate uses a part of the helpers")]

use crenspire_sluggable::{SlugOptions, SluggableServiceProvider};
use laravel::foundation::ApplicationBuilder;
use laravel::model::{Changes, Draft, Hooks, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

laravel::db::migrations!(pub fn migrations = "tests/migrations");

/// A post whose slug is unique per tenant and follows its title.
#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub tenant_id: i64,
    pub title: String,
    pub slug: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Post {
    pub fn slugs() -> SlugOptions<Self> {
        SlugOptions::new(Post::slug)
            .from(Post::title)
            .scope(Post::tenant_id)
            .on_update(true)
    }
}

impl Hooks for Post {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        Self::slugs().fill(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if let Some(slug) = Self::slugs().refresh(self, changes).await? {
            self.slug = slug;
        }

        Ok(())
    }
}

/// An author whose nullable handle is made from two columns, with an underscore and a short
/// maximum length, and never changes.
#[model(hooks)]
pub struct Author {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub handle: Option<String>,
}

impl Hooks for Author {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        SlugOptions::new(Author::handle)
            .from(Author::first_name)
            .from(Author::last_name)
            .separator("_")
            .max_length(12)
            .fill(draft)
            .await
    }
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])
        .with_providers(|providers| {
            providers.add(SluggableServiceProvider);
        })
        .with_migrations(migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}
