mod common;

use common::{Author, Post};
use crenspire_sluggable::{EmptySlug, find_by_slug, find_by_slug_or_fail};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn creating_makes_a_unique_slug_from_the_title(_app: Application) -> laravel::Result<()> {
    let first = create!(Post {
        tenant_id: 1,
        title: "Hello World!"
    })
    .await?;
    let second = create!(Post {
        tenant_id: 1,
        title: "Hello, world"
    })
    .await?;
    let third = create!(Post {
        tenant_id: 1,
        title: "hello world"
    })
    .await?;
    let other_tenant = create!(Post {
        tenant_id: 2,
        title: "Hello world"
    })
    .await?;

    assert_eq!(first.slug, "hello-world");
    assert_eq!(second.slug, "hello-world-2");
    assert_eq!(third.slug, "hello-world-3");
    assert_eq!(other_tenant.slug, "hello-world");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_slug_set_by_hand_is_kept_and_made_unique(_app: Application) -> laravel::Result<()> {
    let custom = create!(Post {
        tenant_id: 1,
        title: "Anything",
        slug: "launch"
    })
    .await?;
    let again = create!(Post {
        tenant_id: 1,
        title: "Else",
        slug: "launch"
    })
    .await?;

    assert_eq!(custom.slug, "launch");
    assert_eq!(again.slug, "launch-2");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn updates_follow_the_title(_app: Application) -> laravel::Result<()> {
    create!(Post {
        tenant_id: 1,
        title: "Taken"
    })
    .await?;
    let mut post = create!(Post {
        tenant_id: 1,
        title: "Draft"
    })
    .await?;

    update!(post { title: "Taken" }).await?;
    assert_eq!(post.slug, "taken-2");

    // Punctuation alone doesn't change the slug's words.
    update!(post { title: "Taken!" }).await?;
    assert_eq!(post.slug, "taken-2");

    // A slug written by hand wins, made unique.
    update!(post { slug: "taken" }).await?;
    assert_eq!(post.slug, "taken-2");
    update!(post { slug: "custom" }).await?;
    assert_eq!(post.slug, "custom");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn several_columns_a_separator_a_maximum_length_and_ascii(_app: Application) -> laravel::Result<()> {
    let first = create!(Author {
        first_name: "Zoë",
        last_name: "Ångström"
    })
    .await?;
    let second = create!(Author {
        first_name: "Zoe",
        last_name: "Angstrom"
    })
    .await?;

    assert_eq!(first.handle.as_deref(), Some("zoe_angstrom"));
    assert_eq!(second.handle.as_deref(), Some("zoe_angstr_2"));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_title_without_words_is_an_error(_app: Application) {
    let error = create!(Post {
        tenant_id: 1,
        title: "!!!"
    })
    .await
    .expect_err("an empty slug should fail the create");

    assert!(error.downcast_ref::<EmptySlug>().is_some(), "got {error}");
}

#[laravel::test(app = common::create)]
async fn finding_by_slug(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        tenant_id: 1,
        title: "Find me"
    })
    .await?;

    let found = find_by_slug(Post::slug, "find-me")
        .await?
        .expect("the post should be found");
    assert_eq!(found.id, post.id);
    assert!(find_by_slug(Post::slug, "missing").await?.is_none());
    assert!(find_by_slug_or_fail(Post::slug, "missing").await.is_err());

    Ok(())
}

#[laravel::test]
async fn a_maximum_length_without_room_for_a_suffix_stops_the_application() {
    let error = common::configure()
        .with_env("SLUGGABLE_MAX_LENGTH", "3")
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("SLUGGABLE_MAX_LENGTH"), "got {error}");
}
