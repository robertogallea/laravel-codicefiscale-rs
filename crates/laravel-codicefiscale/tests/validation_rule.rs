//! The codice fiscale rule through an input struct, in an application booted
//! with the package's provider (seam 2).

mod support;

use laravel::Application;
use laravel::testing::MakesHttpRequests;
use laravel::validation::{Valid, Validate, ValidationError};
use laravel_codicefiscale::{CodiceFiscaleRule, Locale, MessageKey};
use serde_json::json;

#[laravel::input]
#[validate(anyone)]
struct Registration {
    #[validate(required, CodiceFiscaleRule::new())]
    codice_fiscale: String,
}

/// The messages the rule gives `codice_fiscale`, validating in the
/// application's scope.
async fn messages(app: &Application, codice_fiscale: &str) -> Vec<String> {
    app.boot().await.expect("the application boots");
    let input = Registration {
        codice_fiscale: codice_fiscale.into(),
    };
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

#[laravel::test(app = support::app)]
async fn a_valid_codice_fiscale_passes() {
    let input = Registration {
        codice_fiscale: "RSSMRA95E05H501W".into(),
    };

    input.validate().await.expect("the codice fiscale is valid");
}

/// One code per failure kind, each with exactly one failure, taken from the
/// golden validation corpus.
const FAILURES: [(&str, MessageKey); 5] = [
    ("RSSMRA95E05H50", MessageKey::InvalidFormat),
    ("RSSMRA95E05H501A", MessageKey::InvalidChecksum),
    ("RSSMRA95D31H501K", MessageKey::InvalidDate),
    ("RSSMRA95E05F205Z", MessageKey::UnknownBirthPlace),
    ("RSSMRA80E05H837P", MessageKey::BirthPlaceNotAttributable),
];

#[laravel::test]
async fn each_failure_kind_gives_its_own_english_message() {
    let expected = [
        "The codice fiscale is not a validly formatted codice fiscale.",
        "The codice fiscale has an invalid check character.",
        "The codice fiscale encodes a date that does not exist.",
        "The codice fiscale references a birthplace that is not recognized.",
        "The codice fiscale references a birthplace that had already ceased to exist on the encoded date.",
    ];
    let app = support::app();

    for ((code, key), expected) in FAILURES.into_iter().zip(expected) {
        assert_eq!(messages(&app, code).await, [expected], "{code} ({key:?})");
    }
}

#[laravel::test]
async fn each_failure_kind_gives_its_own_italian_message_when_the_locale_is_it() {
    let expected = [
        "Il campo codice fiscale non è un codice fiscale correttamente formattato.",
        "Il campo codice fiscale presenta un carattere di controllo non valido.",
        "Il campo codice fiscale codifica una data inesistente.",
        "Il campo codice fiscale fa riferimento a un luogo di nascita non riconosciuto.",
        "Il campo codice fiscale fa riferimento a un luogo di nascita già cessato alla data codificata.",
    ];
    let app = support::app_with([("CODICEFISCALE_LOCALE", "it".to_owned())], |_| {});

    for ((code, key), expected) in FAILURES.into_iter().zip(expected) {
        assert_eq!(messages(&app, code).await, [expected], "{code} ({key:?})");
    }
}

#[laravel::test]
async fn the_locale_can_be_set_in_config_code() {
    let app = support::app_with([], |config| {
        config
            .section_mut::<laravel_codicefiscale::CodiceFiscaleConfig>()
            .locale = Locale::It;
    });

    assert_eq!(
        messages(&app, "RSSMRA95E05H501A").await,
        ["Il campo codice fiscale presenta un carattere di controllo non valido."]
    );
}

#[laravel::test]
async fn a_config_override_replaces_exactly_one_message() {
    let app = support::app_with(
        [(
            "CODICEFISCALE_MESSAGE_INVALID_CHECKSUM",
            "Check :attribute again.".to_owned(),
        )],
        |_| {},
    );

    assert_eq!(
        messages(&app, "RSSMRA95E05H501A").await,
        ["Check codice fiscale again."]
    );
    assert_eq!(
        messages(&app, "RSSMRA95D31H501K").await,
        ["The codice fiscale encodes a date that does not exist."]
    );
}

#[laravel::test]
async fn several_failures_are_reported_in_the_cores_order_in_one_message() {
    let app = support::app();

    // invalid_checksum, invalid_date and unknown_birth_place (corpus).
    assert_eq!(
        messages(&app, "RSSMRA95D31F205A").await,
        [concat!(
            "The codice fiscale has an invalid check character. ",
            "The codice fiscale encodes a date that does not exist. ",
            "The codice fiscale references a birthplace that is not recognized."
        )]
    );
}

#[laravel::test]
async fn a_submitted_form_is_validated_and_answered_with_a_422() {
    let app = support::builder()
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/registrations", |Valid(_): Valid<Registration>| async {
                    "saved"
                });
            });
        })
        .create();

    app.post("/api/registrations")
        .json(json!({"codice_fiscale": "RSSMRA95E05H501W"}))
        .await
        .assert_ok();
    app.post("/api/registrations")
        .json(json!({"codice_fiscale": "RSSMRA95E05H501A"}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[(
            "codice_fiscale",
            "The codice fiscale has an invalid check character.",
        )]);
    app.post("/api/registrations")
        .json(json!({"codice_fiscale": 42}))
        .await
        .assert_status(422)
        .assert_invalid(&["codice_fiscale"]);
}

#[laravel::test]
async fn the_label_is_the_attribute() {
    #[laravel::input]
    #[validate(anyone)]
    struct Labelled {
        #[validate(CodiceFiscaleRule::new(), label = "tax code")]
        code: String,
    }
    let app = support::app();
    app.boot().await.unwrap();
    let input = Labelled {
        code: "RSSMRA95E05H501A".into(),
    };

    let Err(ValidationError::Invalid(errors)) = app.scope(async || input.validate().await).await
    else {
        panic!("the code is invalid");
    };

    assert_eq!(
        errors.errors()["code"],
        ["The tax code has an invalid check character."]
    );
}

#[laravel::input]
#[validate(anyone)]
struct ItalianRegistration {
    #[validate(required, CodiceFiscaleRule::new().locale(Locale::It))]
    codice_fiscale: String,
}

#[laravel::input]
#[validate(anyone)]
struct EnglishRegistration {
    #[validate(required, CodiceFiscaleRule::new().locale(Locale::En))]
    codice_fiscale: String,
}

#[laravel::test]
async fn a_rule_with_an_italian_locale_gives_italian_messages_when_the_configured_locale_is_en() {
    let app = support::app_with([("CODICEFISCALE_LOCALE", "en".to_owned())], |_| {});
    let input = ItalianRegistration {
        codice_fiscale: "RSSMRA95E05H501A".into(),
    };

    assert_eq!(
        support::messages_of(&app, input).await,
        ["Il campo codice fiscale presenta un carattere di controllo non valido."]
    );
}

#[laravel::test]
async fn a_rule_with_an_english_locale_gives_english_messages_when_the_configured_locale_is_it() {
    let app = support::app_with([("CODICEFISCALE_LOCALE", "it".to_owned())], |_| {});
    let input = EnglishRegistration {
        codice_fiscale: "RSSMRA95E05H501A".into(),
    };

    assert_eq!(
        support::messages_of(&app, input).await,
        ["The codice fiscale has an invalid check character."]
    );
}

#[laravel::test]
async fn every_sentence_of_a_several_failure_message_is_in_the_rules_locale() {
    let app = support::app_with([("CODICEFISCALE_LOCALE", "en".to_owned())], |_| {});
    // invalid_checksum, invalid_date and unknown_birth_place (corpus).
    let input = ItalianRegistration {
        codice_fiscale: "RSSMRA95D31F205A".into(),
    };

    assert_eq!(
        support::messages_of(&app, input).await,
        [concat!(
            "Il campo codice fiscale presenta un carattere di controllo non valido. ",
            "Il campo codice fiscale codifica una data inesistente. ",
            "Il campo codice fiscale fa riferimento a un luogo di nascita non riconosciuto."
        )]
    );
}

#[laravel::test]
async fn a_config_override_wins_over_the_rules_locale() {
    let app = support::app_with(
        [
            ("CODICEFISCALE_LOCALE", "en".to_owned()),
            (
                "CODICEFISCALE_MESSAGE_INVALID_CHECKSUM",
                "Check :attribute again.".to_owned(),
            ),
        ],
        |_| {},
    );
    let input = ItalianRegistration {
        codice_fiscale: "RSSMRA95E05H501A".into(),
    };

    assert_eq!(
        support::messages_of(&app, input).await,
        ["Check codice fiscale again."]
    );
}
