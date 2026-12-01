//! `codice-fiscale:install-skill` and the skill it installs (seam 6).

use std::path::{Path, PathBuf};

use laravel::Application;
use laravel::testing::MakesConsoleRequests;
use laravel_codicefiscale::{CodiceFiscaleServiceProvider, SKILL};
use tempfile::TempDir;

/// An application whose base path is an empty temp folder.
fn app_in(base: &Path) -> Application {
    Application::configure()
        .for_testing(base)
        .with_providers(|providers| {
            providers.add(CodiceFiscaleServiceProvider);
        })
        .create()
}

fn default_target(base: &Path) -> PathBuf {
    base.join(".claude/skills/using-laravel-codicefiscale/SKILL.md")
}

#[laravel::test]
async fn it_writes_the_bundled_skill_into_the_apps_skills_folder() {
    let base = TempDir::new().unwrap();

    app_in(base.path())
        .command("codice-fiscale:install-skill")
        .await
        .assert_successful()
        .assert_output_contains(".claude/skills/using-laravel-codicefiscale/SKILL.md");

    let written = std::fs::read_to_string(default_target(base.path())).unwrap();
    assert_eq!(written, SKILL);
    assert!(written.starts_with("---\nname: using-laravel-codicefiscale\n"));
}

#[laravel::test]
async fn it_refuses_to_overwrite_an_existing_file_and_leaves_it_untouched() {
    let base = TempDir::new().unwrap();
    let target = default_target(base.path());
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "my own edits").unwrap();

    app_in(base.path())
        .command("codice-fiscale:install-skill")
        .await
        .assert_failed()
        .assert_error_output_contains("--force");

    assert_eq!(std::fs::read_to_string(&target).unwrap(), "my own edits");
}

#[laravel::test]
async fn a_second_run_is_refused_and_force_overwrites() {
    let base = TempDir::new().unwrap();
    let app = app_in(base.path());
    app.command("codice-fiscale:install-skill")
        .await
        .assert_successful();
    let target = default_target(base.path());
    std::fs::write(&target, "edited").unwrap();

    app.command("codice-fiscale:install-skill")
        .await
        .assert_failed();
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "edited");

    app.command("codice-fiscale:install-skill --force")
        .await
        .assert_successful();
    assert_eq!(std::fs::read_to_string(&target).unwrap(), SKILL);
}

#[laravel::test]
async fn path_picks_another_skills_folder_relative_to_the_app_or_absolute() {
    let base = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    let app = app_in(base.path());

    app.command("codice-fiscale:install-skill --path .agents/skills")
        .await
        .assert_successful();
    app.command(&format!(
        "codice-fiscale:install-skill --path {}",
        elsewhere.path().display()
    ))
    .await
    .assert_successful();

    let relative = base
        .path()
        .join(".agents/skills/using-laravel-codicefiscale/SKILL.md");
    assert_eq!(std::fs::read_to_string(relative).unwrap(), SKILL);
    let absolute = elsewhere
        .path()
        .join("using-laravel-codicefiscale/SKILL.md");
    assert_eq!(std::fs::read_to_string(absolute).unwrap(), SKILL);
    assert!(!default_target(base.path()).exists());
}

#[laravel::test]
async fn booting_the_app_and_running_other_commands_installs_nothing() {
    let base = TempDir::new().unwrap();
    let app = app_in(base.path());
    app.command("list").await.assert_successful();

    assert!(!base.path().join(".claude").exists());
}

#[test]
fn the_skill_has_no_php_in_it() {
    for needle in ["<?php", "$this", "artisan", "Eloquent", "composer", "->"] {
        assert!(!SKILL.contains(needle), "the skill mentions `{needle}`");
    }
    // `use Vendor\Namespace\Class;` and `Foo\Bar` namespace separators.
    assert!(!SKILL.contains('\\'), "the skill has a backslash");
}

#[test]
fn the_skill_uses_the_glossary_terms_and_the_rust_api() {
    for term in [
        "BirthPlaceCode",
        "BirthPlace",
        "Domestic birthplace",
        "Foreign birthplace",
        "Omocodia",
        "Canonical form",
        "Reference-date resolution",
        "Plausible birth date",
        "Attributable birthplace code",
        "Attributable era",
        "Retired birthplace code",
        "CodiceFiscaleRule",
        "CodiceFiscaleMatchRule",
        "CodiceFiscaleColumn",
        "LenientCodiceFiscaleColumn",
        "fake_codice_fiscale",
        "codice-fiscale:update-places",
        "Generator",
        "Parser",
        "Validator",
        "Matcher",
    ] {
        assert!(SKILL.contains(term), "the skill never says `{term}`");
    }
    // Words the glossary tells us to avoid.
    for avoided in ["homograph", "successor code", "historical code"] {
        assert!(
            !SKILL.to_lowercase().contains(avoided),
            "the skill uses the avoided term `{avoided}`"
        );
    }
}
