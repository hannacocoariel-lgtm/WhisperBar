//! Plattformunabhängige Kernlogik für Zustandsübergänge und kleine,
//! deterministische Textbefehle.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    Idle,
    Recording,
    Transcribing,
    Inserting,
    Done,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition {
    pub from: AppState,
    pub to: AppState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateMachine {
    state: AppState,
}

impl Default for StateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl StateMachine {
    pub const fn new() -> Self {
        Self {
            state: AppState::Idle,
        }
    }

    pub const fn state(&self) -> AppState {
        self.state
    }

    pub fn transition(&mut self, next: AppState) -> Result<(), InvalidTransition> {
        let permitted = matches!(
            (self.state, next),
            (AppState::Idle, AppState::Recording)
                | (AppState::Recording, AppState::Transcribing)
                | (AppState::Transcribing, AppState::Inserting)
                | (AppState::Inserting, AppState::Done)
                | (AppState::Recording, AppState::Cancelled)
                | (AppState::Transcribing, AppState::Cancelled)
                | (AppState::Inserting, AppState::Cancelled)
                | (AppState::Recording, AppState::Failed)
                | (AppState::Transcribing, AppState::Failed)
                | (AppState::Inserting, AppState::Failed)
                | (AppState::Done, AppState::Idle)
                | (AppState::Cancelled, AppState::Idle)
                | (AppState::Failed, AppState::Idle)
        );

        if permitted {
            self.state = next;
            Ok(())
        } else {
            Err(InvalidTransition {
                from: self.state,
                to: next,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    German,
    English,
    Spanish,
}

/// Ersetzt explizit gesprochene Satzzeichen- und Absatzbefehle.
/// Unbekannte Wörter bleiben unverändert; dieser Helfer führt kein LLM aus.
pub fn apply_spoken_punctuation(text: &str, language: Language) -> String {
    let commands: &[(&str, &str)] = match language {
        Language::German => &[
            ("neuer Absatz", "\n\n"),
            ("neue Zeile", "\n"),
            ("Ausrufezeichen", "!"),
            ("Fragezeichen", "?"),
            ("Doppelpunkt", ":"),
            ("Semikolon", ";"),
            ("Komma", ","),
            ("Punkt", "."),
        ],
        Language::English => &[
            ("new paragraph", "\n\n"),
            ("new line", "\n"),
            ("exclamation mark", "!"),
            ("question mark", "?"),
            ("colon", ":"),
            ("semicolon", ";"),
            ("comma", ","),
            ("period", "."),
        ],
        Language::Spanish => &[
            ("punto y aparte", "\n\n"),
            ("nueva línea", "\n"),
            ("signo de exclamación", "!"),
            ("signo de interrogación", "?"),
            ("dos puntos", ":"),
            ("punto y coma", ";"),
            ("coma", ","),
            ("punto", "."),
        ],
    };

    let mut result = text.to_owned();
    for (spoken, symbol) in commands {
        result = result.replace(spoken, symbol);
    }
    for punctuation in [",", ".", "!", "?", ":", ";"] {
        result = result.replace(&format!(" {punctuation}"), punctuation);
    }
    result = result.replace(" \n", "\n").replace("\n ", "\n");
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_machine_accepts_happy_path_and_returns_to_idle() {
        let mut machine = StateMachine::new();
        for next in [
            AppState::Recording,
            AppState::Transcribing,
            AppState::Inserting,
            AppState::Done,
            AppState::Idle,
        ] {
            machine.transition(next).unwrap();
        }
        assert_eq!(machine.state(), AppState::Idle);
    }

    #[test]
    fn state_machine_rejects_skipping_audio_processing() {
        let mut machine = StateMachine::new();
        let error = machine.transition(AppState::Done).unwrap_err();
        assert_eq!(
            error,
            InvalidTransition {
                from: AppState::Idle,
                to: AppState::Done
            }
        );
        assert_eq!(machine.state(), AppState::Idle);
    }

    #[test]
    fn state_machine_allows_cancellation_before_delivery() {
        let mut machine = StateMachine::new();
        machine.transition(AppState::Recording).unwrap();
        machine.transition(AppState::Transcribing).unwrap();
        machine.transition(AppState::Cancelled).unwrap();
        assert_eq!(machine.state(), AppState::Cancelled);
    }

    #[test]
    fn spoken_punctuation_is_language_specific() {
        assert_eq!(
            apply_spoken_punctuation("Hallo Komma neuer Absatz Welt Punkt", Language::German),
            "Hallo,\n\nWelt."
        );
        assert_eq!(
            apply_spoken_punctuation("hello comma new paragraph world period", Language::English),
            "hello,\n\nworld."
        );
        assert_eq!(
            apply_spoken_punctuation("hola coma punto y aparte adiós", Language::Spanish),
            "hola,\n\nadiós"
        );
    }

    #[test]
    fn words_are_not_changed_when_no_commands_are_present() {
        let original = "Könnten Sie den Bericht bitte heute prüfen?";
        assert_eq!(
            apply_spoken_punctuation(original, Language::German),
            original
        );
    }
}
