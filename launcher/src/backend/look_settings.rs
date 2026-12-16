//! The launcher look's part of `settings.json`: the accent kept per theme and reduced motion, each
//! dropped alone when it isn't one, an old light appearance moved to the Taiga theme, and the old
//! effects flags ignored.
use super::{Appearance, Settings};
use serde_json::{Map, Value};

/// Drops the look's fields that aren't what they say, each alone, before the rest is read.
pub(super) fn tidy(fields: &mut Map<String, Value>) {
    // An accent per theme that isn't one is dropped alone; a map that isn't one, whole.
    // `Accent::parse` on the borrowed string: the check used to clone the value and
    // deserialize it, allocating twice per entry to learn what the parse already knows.
    match fields.get_mut("theme_accents") {
        Some(Value::Object(accents)) => accents.retain(|_, a| {
            a.as_str()
                .is_some_and(|s| crate::themes::Accent::parse(s).is_some())
        }),
        Some(_) => {
            fields.remove("theme_accents");
        }
        None => {}
    }
    // The old effects flags are gone; saved files carrying them lose only those keys.
    fields.remove("effects");
    if fields
        .get("reduce_motion")
        .is_some_and(|v| !v.is_boolean() && !v.is_null())
    {
        fields.remove("reduce_motion");
    }
}

/// A theme is one look now: the light appearance became the Taiga theme, and dark or the system's
/// opens on the saved theme. Saved back as dark, so this runs once.
pub(super) fn settle(settings: &mut Settings) {
    if settings.appearance == Appearance::Light {
        settings.theme = Some(crate::themes::TAIGA.id.to_string());
        settings.accent =
            crate::themes::starting_accent(settings.theme.as_deref(), &settings.theme_accents);
    }
    settings.appearance = Appearance::Dark;
}

#[cfg(test)]
mod tests {
    use super::Settings;

    /// A wrong accent under one theme, or a motion choice that isn't one, loses only itself.
    #[test]
    fn theme_accents_and_motion_survive_bad_entries() {
        let s = Settings::parse(
            r##"{"theme_accents": {"sunrise": "#c2366f", "nord": 12, "horizon": "teal"},
                "reduce_motion": "yes", "game_args": "--x"}"##,
        );
        assert_eq!(s.game_args, "--x");
        assert_eq!(s.reduce_motion, None);
        assert_eq!(s.theme_accents.len(), 2);
        assert_eq!(s.theme_accents["horizon"], crate::themes::Accent::TEAL);
        let s = Settings::parse(r#"{"theme_accents": [1], "reduce_motion": true}"#);
        assert!(s.theme_accents.is_empty());
        assert_eq!(s.reduce_motion, Some(true));
        let saved = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!saved.contains("theme_accents") && !saved.contains("reduce_motion"));
    }

    #[test]
    fn old_effects_flags_are_ignored_without_losing_the_rest() {
        for effects in [r#"{"glow": false, "sheen": "no"}"#, "3"] {
            let s = Settings::parse(&format!(r#"{{"effects": {effects}, "game_args": "--x"}}"#));
            assert_eq!(s.game_args, "--x");
            let saved = serde_json::to_string(&s).unwrap();
            assert!(!saved.contains("\"effects\""));
        }
    }
}
