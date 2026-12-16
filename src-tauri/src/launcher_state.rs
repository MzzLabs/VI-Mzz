//! Canonical, persistent launcher state machine.
//!
//! The UI renders this state; it never decides on its own that the game is
//! ready because one file exists. `READY` requires a valid game, a valid
//! runtime and a verified cache identity.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    NoGame,
    RuntimeMissing,
    CacheMissing,
    Preparing,
    ReadyPartial,
    RuntimeManaged,
    Ready,
    Running,
    Updating,
    Error,
}

impl Phase {
    pub fn next_action(self) -> &'static str {
        match self {
            Phase::NoGame => "install_game",
            Phase::RuntimeMissing => "install_runtime",
            Phase::CacheMissing => "prepare_cache",
            Phase::Preparing => "preparing",
            Phase::ReadyPartial | Phase::RuntimeManaged => "play",
            Phase::Ready => "play",
            Phase::Running => "stop",
            Phase::Updating => "updating",
            Phase::Error => "retry",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeState {
    pub schema_version: u32,
    pub phase: Phase,
    pub next_action: String,
    pub message: String,
    pub game_valid: bool,
    pub runtime_valid: bool,
    pub cache_ready: bool,
    pub cache_verified: bool,
    pub cache_sha: String,
    pub updated_at: String,
}

pub fn compute(
    game_valid: bool,
    runtime_valid: bool,
    cache_ready: bool,
    cache_verified: bool,
    running: bool,
    preparing: bool,
    cache_sha: String,
    updated_at: String,
) -> HomeState {
    let phase = if preparing {
        Phase::Preparing
    } else if running {
        Phase::Running
    } else if !game_valid {
        Phase::NoGame
    } else if !runtime_valid {
        Phase::RuntimeMissing
    } else if !cache_ready {
        Phase::CacheMissing
    } else if !cache_verified {
        Phase::ReadyPartial
    } else {
        Phase::Ready
    };
    let message = match phase {
        Phase::NoGame => "Aucune installation du jeu détectée.",
        Phase::RuntimeMissing => "Le jeu est présent, le runtime compatible manque.",
        Phase::CacheMissing => "Le runtime est prêt, la préparation graphique reste à faire.",
        Phase::Preparing => "Préparation graphique en cours.",
        Phase::ReadyPartial => "Jeu et runtime prêts ; couverture graphique partielle, cache non certifié.",
        Phase::RuntimeManaged => "Le runtime gère la préparation des shaders et pipelines.",
        Phase::Ready => "Jeu et runtime prêts.",
        Phase::Running => "Le jeu est en cours d’exécution.",
        Phase::Updating => "Mise à jour en cours.",
        Phase::Error => "La dernière opération a échoué.",
    };
    HomeState {
        schema_version: 1,
        phase,
        next_action: phase.next_action().into(),
        message: message.into(),
        game_valid,
        runtime_valid,
        cache_ready,
        cache_verified,
        cache_sha,
        updated_at,
    }
}

pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}Z")
}


pub fn write(path: &Path, state: &HomeState) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(state)?)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(game: bool, runtime: bool, cache: bool, verified: bool) -> HomeState {
        compute(game, runtime, cache, verified, false, false, "d09d94".into(), "2026-12-07T00:00:00Z".into())
    }

    #[test]
    fn no_game_comes_first() {
        assert_eq!(state(false, false, false, false).phase, Phase::NoGame);
    }

    #[test]
    fn game_without_runtime_is_not_ready() {
        let s = state(true, false, true, true);
        assert_eq!(s.phase, Phase::RuntimeMissing);
        assert_eq!(s.next_action, "install_runtime");
    }

    #[test]
    fn runtime_without_cache_is_not_ready() {
        assert_eq!(state(true, true, false, false).phase, Phase::CacheMissing);
    }

    #[test]
    fn a_present_but_unverified_cache_is_playable_with_a_warning() {
        let s = state(true, true, true, false);
        assert_eq!(s.phase, Phase::ReadyPartial);
        assert_eq!(s.next_action, "play");
        assert!(!s.cache_verified);
    }

    #[test]
    fn ready_requires_all_three_proofs() {
        let s = state(true, true, true, true);
        assert_eq!(s.phase, Phase::Ready);
        assert_eq!(s.next_action, "play");
    }

    #[test]
    fn running_and_preparing_override_readiness() {
        let running = compute(true, true, true, true, true, false, String::new(), String::new());
        assert_eq!(running.phase, Phase::Running);
        let preparing = compute(true, true, true, true, false, true, String::new(), String::new());
        assert_eq!(preparing.phase, Phase::Preparing);
    }
}
