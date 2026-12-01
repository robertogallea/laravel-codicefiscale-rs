//! The codice fiscale rule compared with sibling input fields, through an
//! input struct (seam 2). Each sibling field has its own rule entry, because a
//! framework rule gives one message per entry.

mod support;

use laravel::Application;
use laravel::validation::{Validate, ValidationError};
use laravel_codicefiscale::{CodiceFiscaleMatchRule, CodiceFiscaleRule};

/// A person's data as a form would submit it; the field names are the
/// application's own, not the core's.
#[laravel::input]
#[validate(anyone)]
struct Registration {
    #[validate(
        required,
        CodiceFiscaleRule::new(),
        CodiceFiscaleMatchRule::first_name("nome"),
        CodiceFiscaleMatchRule::last_name("cognome"),
        CodiceFiscaleMatchRule::birth_date("data_nascita"),
        CodiceFiscaleMatchRule::birth_place("luogo_nascita"),
        CodiceFiscaleMatchRule::gender("sesso")
    )]
    codice_fiscale: String,
    nome: Option<serde_json::Value>,
    cognome: Option<serde_json::Value>,
    data_nascita: Option<serde_json::Value>,
    luogo_nascita: Option<serde_json::Value>,
    sesso: Option<serde_json::Value>,
}

/// Mario Rossi, born 1995-05-05 in Roma, male: `RSSMRA95E05H501W`.
fn mario_rossi() -> Registration {
    Registration {
        codice_fiscale: "RSSMRA95E05H501W".into(),
        nome: Some("Mario".into()),
        cognome: Some("Rossi".into()),
        data_nascita: Some("1995-05-05".into()),
        luogo_nascita: Some("H501".into()),
        sesso: Some("M".into()),
    }
}

/// The messages the rules give `codice_fiscale`, validating in the
/// application's scope.
async fn messages(app: &Application, input: Registration) -> Vec<String> {
    app.boot().await.expect("the application boots");
    match app.scope(async || input.validate().await).await {
        Ok(()) => Vec::new(),
        Err(ValidationError::Invalid(errors)) => errors
            .errors()
            .get("codice_fiscale")
            .cloned()
            .unwrap_or_default(),
        Err(ValidationError::Failed(error)) => panic!("validation could not run: {error}"),
    }
}

#[laravel::test]
async fn a_person_who_matches_every_field_passes() {
    let app = support::app();

    assert_eq!(messages(&app, mario_rossi()).await, Vec::<String>::new());
}

#[laravel::test]
async fn a_mismatching_gender_gives_one_message_naming_the_field() {
    let app = support::app();
    let input = Registration {
        sesso: Some("F".into()),
        ..mario_rossi()
    };

    assert_eq!(
        messages(&app, input).await,
        ["The codice fiscale does not match the provided sesso."]
    );
}

#[laravel::test]
async fn each_field_that_mismatches_gives_exactly_one_message_naming_it() {
    let app = support::app();
    let cases = [
        (
            Registration {
                nome: Some("Luigi".into()),
                ..mario_rossi()
            },
            "nome",
        ),
        (
            Registration {
                cognome: Some("Bianchi".into()),
                ..mario_rossi()
            },
            "cognome",
        ),
        (
            Registration {
                data_nascita: Some("1995-05-06".into()),
                ..mario_rossi()
            },
            "data_nascita",
        ),
        (
            Registration {
                luogo_nascita: Some("F205".into()),
                ..mario_rossi()
            },
            "luogo_nascita",
        ),
        (
            Registration {
                sesso: Some("F".into()),
                ..mario_rossi()
            },
            "sesso",
        ),
    ];

    for (input, name) in cases {
        assert_eq!(
            messages(&app, input).await,
            [format!(
                "The codice fiscale does not match the provided {name}."
            )],
            "{name}"
        );
    }
}

#[laravel::test]
async fn several_mismatching_fields_give_one_message_each() {
    let app = support::app();
    let input = Registration {
        nome: Some("Luigi".into()),
        sesso: Some("F".into()),
        ..mario_rossi()
    };

    assert_eq!(
        messages(&app, input).await,
        [
            "The codice fiscale does not match the provided nome.",
            "The codice fiscale does not match the provided sesso.",
        ]
    );
}

#[laravel::test]
async fn the_mismatch_message_is_italian_when_the_locale_is_it() {
    let app = support::app_with([("CODICEFISCALE_LOCALE", "it".to_owned())], |_| {});
    let input = Registration {
        nome: Some("Luigi".into()),
        sesso: Some("F".into()),
        ..mario_rossi()
    };

    assert_eq!(
        messages(&app, input).await,
        [
            "Il campo codice fiscale non corrisponde al valore fornito per nome.",
            "Il campo codice fiscale non corrisponde al valore fornito per sesso.",
        ]
    );
}

#[laravel::test]
async fn the_mismatch_message_can_be_overridden_from_config() {
    let app = support::app_with(
        [(
            "CODICEFISCALE_MESSAGE_MISMATCH",
            "Check :field against :attribute.".to_owned(),
        )],
        |_| {},
    );
    let input = Registration {
        sesso: Some("F".into()),
        ..mario_rossi()
    };

    assert_eq!(
        messages(&app, input).await,
        ["Check sesso against codice fiscale."]
    );
}

#[laravel::test]
async fn absent_sibling_fields_are_not_compared() {
    let app = support::app();
    let input = Registration {
        nome: None,
        cognome: None,
        data_nascita: None,
        luogo_nascita: None,
        sesso: None,
        ..mario_rossi()
    };

    assert_eq!(messages(&app, input).await, Vec::<String>::new());
}

#[laravel::test]
async fn malformed_sibling_fields_are_not_compared() {
    let app = support::app();
    let input = Registration {
        data_nascita: Some("not a date".into()),
        luogo_nascita: Some("not-a-code".into()),
        sesso: Some("not-a-gender".into()),
        nome: Some(42.into()),
        cognome: Some("   ".into()),
        ..mario_rossi()
    };

    assert_eq!(messages(&app, input).await, Vec::<String>::new());
}

#[laravel::test]
async fn siblings_are_read_leniently_for_date_time_case_and_whitespace() {
    let app = support::app();
    let input = Registration {
        data_nascita: Some("1995-05-05T00:00:00Z".into()),
        luogo_nascita: Some(" h501 ".into()),
        sesso: Some("m".into()),
        ..mario_rossi()
    };

    assert_eq!(messages(&app, input).await, Vec::<String>::new());
}

#[laravel::test]
async fn an_invalid_codice_fiscale_reports_its_failures_and_skips_matching() {
    let app = support::app();
    let input = Registration {
        codice_fiscale: "RSSMRA95E05H501A".into(),
        nome: Some("Luigi".into()),
        sesso: Some("F".into()),
        ..mario_rossi()
    };

    assert_eq!(
        messages(&app, input).await,
        ["The codice fiscale has an invalid check character."]
    );
}

#[laravel::test]
async fn an_invalid_codice_fiscale_reports_its_failures_in_italian_too() {
    let app = support::app_with([("CODICEFISCALE_LOCALE", "it".to_owned())], |_| {});
    let input = Registration {
        codice_fiscale: "RSSMRA95E05H50".into(),
        sesso: Some("F".into()),
        ..mario_rossi()
    };

    assert_eq!(
        messages(&app, input).await,
        ["Il campo codice fiscale non è un codice fiscale correttamente formattato."]
    );
}

#[laravel::test]
async fn the_label_is_the_attribute_of_the_mismatch() {
    #[laravel::input]
    #[validate(anyone)]
    struct Labelled {
        #[validate(
            CodiceFiscaleRule::new(),
            CodiceFiscaleMatchRule::gender("sesso"),
            label = "tax code"
        )]
        code: String,
        sesso: String,
    }
    let app = support::app();
    app.boot().await.unwrap();
    let input = Labelled {
        code: "RSSMRA95E05H501W".into(),
        sesso: "F".into(),
    };

    let Err(ValidationError::Invalid(errors)) = app.scope(async || input.validate().await).await
    else {
        panic!("the gender does not match");
    };

    assert_eq!(
        errors.errors()["code"],
        ["The tax code does not match the provided sesso."]
    );
}
