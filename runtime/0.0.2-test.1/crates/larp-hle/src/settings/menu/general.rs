use super::*;

#[derive(Default)]
pub(super) struct General {
    pub(super) french: bool,
    displays: Vec<(String, String)>,
    pending: Option<Move>,
}

struct Move {
    id: String,
    next_check: Instant,
    deadline: Instant,
}

fn path(settings: &std::path::Path) -> std::path::PathBuf {
    settings.with_file_name("mzz-interface.ini")
}

impl General {
    pub(super) fn load_language(&mut self, settings: &std::path::Path) {
        let path = path(settings);
        self.french = super::super::read_settings(&path).ok().flatten().is_none_or(|text| {
            text.lines().find_map(|line| line.trim().strip_prefix("language=")) != Some("en")
        });
    }
}

fn save_preference(s: &State, key: &str, value: &str) -> std::io::Result<()> {
    let path = path(&s.path);
    let previous = super::super::read_settings(&path)?;
    let mut next = previous.as_deref().unwrap_or("").lines()
        .filter(|line| !line.trim().split_once('=').is_some_and(|(k, _)| k.trim() == key))
        .collect::<Vec<_>>().join("\n");
    if !next.is_empty() {
        next.push('\n');
    }
    next.push_str(&format!("{key}={value}\n"));
    super::super::save(&path, previous.as_deref(), &next)
}

fn message(fr: bool, yes: &'static str, no: &'static str) -> String {
    if fr { yes.into() } else { no.into() }
}

pub(super) fn check_move(s: &mut State) -> bool {
    let Some(pending) = &mut s.menu.general.pending else { return false };
    let now = Instant::now();
    if now < pending.next_check {
        return false;
    }
    pending.next_check = now + Duration::from_millis(120);
    let confirmed = larp_gpu::display_monitors().iter().any(|d| d.current && d.id == pending.id);
    if !confirmed && now < pending.deadline {
        return false;
    }
    let id = s.menu.general.pending.take().unwrap().id;
    let fr = s.menu.general.french;
    s.menu.note = Some(if confirmed {
        match save_preference(s, "monitor", &id) {
            Ok(()) => message(fr, "Écran changé et enregistré.", "Display changed and saved."),
            Err(e) => {
                tracing::warn!(error = %e, "F10 display preference not saved");
                message(fr, "Écran changé. Enregistrement impossible.", "Display changed. Could not save.")
            }
        }
    } else {
        message(fr, "Le changement d’écran n’a pas été confirmé.", "The display change was not confirmed.")
    });
    s.menu.page == GENERAL_PAGE
}

pub(super) fn action(s: &mut State, act: u32) {
    let row = s.menu.cursor[GENERAL_PAGE];
    let fr = s.menu.general.french;
    if let Some(selected) = s.menu.edit {
        let count = if row == 0 { s.menu.general.displays.len() } else { 2 };
        if act & BACK != 0 {
            s.menu.edit = None;
        } else if count == 0 {
            s.menu.edit = None;
        } else if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((selected + count - 1) % count);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((selected + 1) % count);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            if row == 0 {
                let id = s.menu.general.displays[selected].0.clone();
                if larp_gpu::select_display_monitor(&id) {
                    let now = Instant::now();
                    s.menu.general.pending = Some(Move {
                        id, next_check: now, deadline: now + Duration::from_secs(3),
                    });
                    s.menu.note = Some(message(fr, "Déplacement en cours…", "Moving window…"));
                } else {
                    s.menu.note = Some(message(fr, "Cet écran est indisponible.", "This display is unavailable."));
                }
            } else {
                let fr = selected == 0;
                match save_preference(s, "language", if fr { "fr" } else { "en" }) {
                    Ok(()) => {
                        s.menu.general.french = fr;
                        s.menu.note = None;
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "F10 language preference not saved");
                        s.menu.note = Some(message(s.menu.general.french, "Impossible d’enregistrer la langue.", "Could not save the language."));
                    }
                }
            }
        }
        return;
    }
    if act & (UP | DOWN) != 0 {
        s.menu.cursor[GENERAL_PAGE] = 1 - row;
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (GENERAL_PAGE + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (GENERAL_PAGE + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        s.menu.note = None;
        if row == 0 {
            if s.menu.general.pending.is_some() {
                return;
            }
            let displays = larp_gpu::display_monitors();
            let current = displays.iter().position(|d| d.current).unwrap_or(0);
            s.menu.general.displays = displays.into_iter().map(|d| (d.id, d.name)).collect();
            if !s.menu.general.displays.is_empty() {
                s.menu.edit = Some(current);
            }
        } else {
            s.menu.edit = Some(usize::from(!fr));
        }
    } else if act & BACK != 0 {
        close(s);
    }
}

pub(super) fn show(s: &State) {
    let fr = s.menu.general.french;
    let selected = s.menu.cursor[GENERAL_PAGE];
    let mut rows = vec![title_bar(GENERAL_PAGE, fr), rule()];
    let actual_display = larp_gpu::display_monitors().into_iter().find(|d| d.current);
    for (i, label) in if fr { ["Écran du jeu", "Langue de F10"] } else { ["Game display", "F10 language"] }.into_iter().enumerate() {
        let editing = s.menu.edit.filter(|_| i == selected);
        let value = if i == 0 {
            let display = editing.and_then(|index| s.menu.general.displays.get(index).map(|d| (&d.0, &d.1)))
                .or_else(|| actual_display.as_ref().map(|d| (&d.id, &d.name)));
            display.map(|(id, name)| {
                let number = id.rsplit_once("DISPLAY").map_or(id.as_str(), |(_, n)| n);
                let name: String = name.chars().take(17).collect();
                format!("{number} · {name}")
            }).unwrap_or_else(|| message(fr, "Indisponible", "Unavailable"))
        } else if editing.unwrap_or(usize::from(!fr)) == 0 { "Français".into() } else { "English".into() };
        rows.push(row(if i == selected { Band::Selected } else { Band::Plain }, vec![
            span(LABEL_AT, label, Tone::Text),
            span(VALUE_AT, if editing.is_some() { format!("< {value} >") } else { value }, Tone::Value),
        ]));
    }
    rows.push(rule());
    let explanation = match (fr, selected) {
        (true, 0) => "Déplace la fenêtre et mémorise l’écran pour le prochain lancement.",
        (true, _) => "Change la langue du menu F10.",
        (false, 0) => "Moves the window and remembers the display for the next launch.",
        (false, _) => "Changes the F10 menu language.",
    };
    rows.push(row(Band::Plain, vec![span(1, explanation, Tone::Text)]));
    if let Some(note) = &s.menu.note {
        rows.push(row(Band::Plain, vec![span(1, note.clone(), Tone::Later)]));
    }
    rows.push(rule());
    let hints = if s.menu.edit.is_some() {
        "Left/Right choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide"
    };
    rows.push(row(Band::Plain, vec![span(1, french::text(fr, hints), Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows });
}
