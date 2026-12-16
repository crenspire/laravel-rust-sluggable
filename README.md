# crenspire-sluggable

<!-- crenspire:header -->
![Laravel Rust 0.3](https://img.shields.io/badge/Laravel%20Rust-0.3-ff2d20) ![Rust 1.99+](https://img.shields.io/badge/rust-1.99%2B-dea584) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Also available for Laravel Go: [crenspire/laravel-go-sluggable](https://github.com/crenspire/laravel-go-sluggable).

<!-- crenspire:docs -->
**Documentation:** [crenspire.github.io/laravel-rust-sluggable](https://crenspire.github.io/laravel-rust-sluggable/)

Unique URL slugs for [Laravel Rust](https://github.com/laravel/rust-framework) models, in the spirit of `spatie/laravel-sluggable`. It's the Rust counterpart of the Go package `github.com/crenspire/laravel-go-sluggable` and reads the same environment variables.

> [!NOTE]
> Laravel Rust is in beta (0.x). This crate targets `laravel-rust` 0.3 and may need changes when the framework releases breaking changes.

## Installation

```shell
cargo add crenspire-sluggable
```

Until the crate is published on crates.io, add it from GitHub instead:

```shell
cargo add crenspire-sluggable --git https://github.com/crenspire/laravel-rust-sluggable
```

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(crenspire_sluggable::SluggableServiceProvider);
    })
```

The crate has no tables. Give each sluggable table a `slug` column with a unique index (or one on the scope columns and the slug), so two concurrent inserts can never store the same slug.

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `SLUGGABLE_SEPARATOR` | `-` | Joins the slug's words and its `-2` suffix. |
| `SLUGGABLE_MAX_LENGTH` | `250` | Most characters in a slug, suffix included. `0` means no limit. |
| `SLUGGABLE_ASCII` | `true` | Transliterate with `Str::ascii`, so `Café Straße` becomes `cafe-strasse`. |

The Go package's `SLUGGABLE_COLUMN` has no counterpart: in Rust you name the typed column. The application refuses to boot with a maximum length from 1 to 7, which leaves no room for a suffix. Change the settings in code with `config.section_mut::<SluggableConfig>()` in `with_config`.

## Making a model sluggable

Describe the slug with `SlugOptions` and call it from the model's [hooks](https://github.com/laravel/rust-framework/blob/0.x/docs/models.md#hooks):

```rust
use crenspire_sluggable::SlugOptions;
use laravel::model::{Changes, Draft, Hooks, model};

#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub tenant_id: i64,
    pub title: String,
    pub slug: String,
}

impl Post {
    fn slugs() -> SlugOptions<Self> {
        SlugOptions::new(Post::slug)
            .from(Post::title)
            .scope(Post::tenant_id) // unique per tenant
            .on_update(true)        // follow the title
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
```

Now `create!(Post { tenant_id: 1, title: "Hello World" })` fills `hello-world`, the next one `hello-world-2`. Because the model declares `hooks`, `create!` no longer requires the `slug` column. A slug you set yourself is kept and made unique.

| Method | Meaning |
| --- | --- |
| `new(column)` | The `String` or `Option<String>` column that holds the slug. |
| `from(column)` | A column the slug is made from; several are joined with spaces. |
| `scope(column)` | A column whose value scopes uniqueness. |
| `separator`, `max_length`, `ascii` | Override the configuration for this model. |
| `on_update(true)` | Regenerate the slug when an update of a source column leaves it no longer matching. |
| `prevent_overwrite(true)` | Keep an existing slug exactly as it is. |
| `allow_duplicates(true)` | Skip the uniqueness check. |
| `suffix_start(n)` | First suffix, `2` by default. |
| `generate(fn)` | Replace `Str::slug_with`, for a language `Str::ascii` doesn't cover. |

A title with no letters or digits fails the create with `EmptySlug`, a `422`. Text that `Str::ascii` can't transliterate, such as Hindi, keeps its own letters.

With `on_update`, an update that changes the slug column itself keeps your slug (made unique); one that changes the title gets a new slug unless the old one still matches. To backfill existing rows, call `slugs().regenerate(&post).await?` and save the result with `update!`.

## Finding models by slug

```rust
let post = crenspire_sluggable::find_by_slug(Post::slug, "hello-world").await?;          // Option<Post>
let post = crenspire_sluggable::find_by_slug_or_fail(Post::slug, "hello-world").await?;  // 404 when missing
```

For route model binding, use the framework's own: `route.get("/posts/{post:slug}", posts::show)` with a `post: Post` handler argument, or `#[model(route_key = "slug")]` so every route and `route!(posts::show, &post)` use the slug.

## Testing

```shell
cargo test
```

The tests use an in-memory SQLite database.

## Roadmap

- A `sluggable:regenerate` command
- Old-slug history with redirects
- Per-language transliteration tables

## More packages

This package is one of crenspire's community packages for Laravel Rust. See them all at [github.com/crenspire](https://github.com/crenspire).

## License

MIT
