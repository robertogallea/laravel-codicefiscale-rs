#![doc = include_str!("../README.md")]

#[cfg(feature = "model")]
mod column;
mod command;
mod config;
mod download;
#[cfg(feature = "fake")]
mod fake;
mod install_skill;
mod match_rule;
mod messages;
mod places;
mod provider;
mod rule;

#[cfg(feature = "model")]
pub use column::{CodiceFiscaleColumn, LenientCodiceFiscaleColumn};
pub use command::UpdatePlaces;
pub use config::{CodiceFiscaleConfig, Locale, ParseLocaleError, Sources};
#[cfg(feature = "fake")]
pub use fake::{fake_codice_fiscale, fake_codice_fiscale_on};
pub use install_skill::{InstallSkill, SKILL};
pub use match_rule::CodiceFiscaleMatchRule;
pub use messages::MessageKey;
pub use places::BirthPlaces;
pub use provider::{CodiceFiscaleServiceProvider, RELOAD_TICK};
pub use rule::CodiceFiscaleRule;

// The bundled skill's example is compiled with the doctests too.
#[cfg(doctest)]
#[doc = include_str!("../skills/using-laravel-codicefiscale/SKILL.md")]
struct SkillExamples;
