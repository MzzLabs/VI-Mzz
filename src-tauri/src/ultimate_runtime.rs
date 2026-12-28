use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub(crate) const VODKA_071: &str =
    "beeed5c182ceb16b501bd7661a7fd0d35a83ab5bc13f46f888ce18e9dfb32d6f";
const PREFIX: &str = "MZZ XStore session sha256=";
pub(crate) const PRODUCTS: [&str; 2] = ["9PN4LLBR8RCH", "9PLVSSH8849X"];
const QUERY: &str = "store: durable licence asked ";

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Recognition {
    #[default]
    Unverified,
    Recognized,
    NotRecognized,
    Incompatible,
    Checking,
    NoQuery,
    InsufficientLog,
}

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
pub(crate) struct Observation {
    pub state: Recognition,
    pub at: Option<String>,
}

pub(crate) fn version(sha: &str) -> Option<&'static str> {
    match sha {
        crate::continued::SHA => Some(crate::continued::TITLE),
        crate::continued::VICE_SHA => Some(crate::continued::VICE_TITLE),
        VODKA_071 => Some("VODKA 0.7.1"),
        crate::larp::MZZ_VODKA_REV1_SHA => Some("Mzz Vodka Fix 0.6.3 rev.1"),
        crate::moonshot::RC2_DLL => Some("MZZvice 2.3 RC2"),
        crate::moonshot::RC1_DLL => Some("MZZvice 2.3 RC1"),
        crate::moonshot::VICE23_DLL => Some("MZZvice 2.3"),
        crate::moonshot::HOTFIX_DLL => Some("MZZvice 2.2"),
        crate::moonshot::SHA | crate::moonshot::COMPAT_DLL => Some("MZZvice 2.1"),
        crate::ultimate::LMB_081 => Some("Larp More Better 0.8.1"),
        _ => None,
    }
}

pub(crate) fn mark(log: &mut fs::File, sha: &str) -> std::io::Result<()> {
    writeln!(log, "{PREFIX}{sha}")?;
    Ok(())
}

fn trim_ansi(line: &str) -> String {
    let mut chars = line.chars();
    let mut clean = String::new();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.clone().next() == Some('[') {
            chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            clean.push(ch);
        }
    }
    clean
}

fn probe(line: &str) -> Option<(usize, Observation)> {
    let line = trim_ansi(line);
    let negative = "store: durable licence asked, not owned ";
    let (prefix, fields, denied) = if let Some((p, f)) = line.split_once(negative) {
        (p, f, true)
    } else {
        let (p, f) = line.split_once(QUERY)?;
        (p, f, false)
    };
    if !prefix.contains("larp_hle::modules::xstore") {
        return None;
    }
    let mut fields = fields.split_whitespace();
    let product = fields.next()?.strip_prefix("store_id=")?.trim_matches('"');
    let index = PRODUCTS.iter().position(|id| *id == product)?;
    let state = match if denied { "owned=false" } else { fields.next()? } {
        "owned=true" => Recognition::Recognized,
        "owned=false" => Recognition::NotRecognized,
        _ => return None,
    };
    let at = prefix
        .split_whitespace()
        .next()
        .filter(|value| value.ends_with('Z'))
        .map(str::to_string);
    Some((index, Observation { state, at }))
}

#[cfg(test)]
fn read_log(
    mut lines: impl Iterator<Item = std::io::Result<String>>,
    sha: &str,
) -> Option<[Observation; 2]> {
    let header = lines.next()?.ok()?;
    if header.trim_end().strip_prefix(PREFIX) != Some(sha) {
        return None;
    }
    let mut states: [Observation; 2] = Default::default();
    for line in lines.map_while(Result::ok) {
        if let Some((index, observation)) = probe(&line) {
            states[index] = observation;
        }
    }
    Some(states)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Session {
    id: String,
    pid: u32,
    sha: String,
    #[serde(default)]
    runtime: Option<String>,
    responses: [Observation; 2],
    declared: Option<[bool; 2]>,
    #[serde(default)]
    requested: Option<[bool; 2]>,
}

struct Running {
    session: Session,
    log: PathBuf,
    offset: u64,
    partial: Vec<u8>,
    missed_bytes: bool,
}

impl Running {
    fn sample(&mut self) {
        const MAX_BATCH: u64 = 512 * 1024;
        let Ok(mut file) = fs::File::open(&self.log) else {
            self.missed_bytes = true;
            return;
        };
        let Ok(length) = file.metadata().map(|metadata| metadata.len()) else {
            return;
        };
        if length < self.offset {
            self.missed_bytes = true;
            return;
        }
        // A startup burst can contain the only store replies. Keep the cursor
        // contiguous, even when the launcher has not polled for several seconds.
        if length == self.offset { return; }
        if file.seek(SeekFrom::Start(self.offset)).is_err() {
            self.missed_bytes = true;
            return;
        }
        let mut bytes = Vec::new();
        if file.take(MAX_BATCH).read_to_end(&mut bytes).is_err() {
            self.missed_bytes = true;
            return;
        }
        self.offset += bytes.len() as u64;
        self.partial.extend(bytes);
        let Some(end) = self.partial.iter().rposition(|byte| *byte == b'\n') else {
            if self.partial.len() > 4096 {
                self.partial.clear();
                self.missed_bytes = true;
            }
            return;
        };
        for raw in self.partial[..end].split(|byte| *byte == b'\n') {
            let line = String::from_utf8_lossy(raw);
            if line.contains("larp_hle::modules::xstore")
                && line.contains("store: add-ons the user owns")
            {
                if let Some((_, fields)) = trim_ansi(&line).split_once("owned=") {
                    if let Ok(ids) = serde_json::from_str::<Vec<String>>(fields.trim()) {
                        self.session.declared =
                            Some(PRODUCTS.map(|id| ids.iter().any(|entry| entry == id)));
                    }
                }
            }
            if let Some((index, response)) = probe(&line) {
                self.session.responses[index] = response;
            }
        }
        self.partial.drain(..=end);
    }

    fn finish(mut self) -> Session {
        // Drain the backlog at exit, bounded by the size at shutdown.
        let end = fs::metadata(&self.log).map(|m| m.len()).unwrap_or(self.offset);
        loop {
            let before = self.offset;
            self.sample();
            if self.offset >= end || self.offset == before { break; }
        }
        for response in &mut self.session.responses {
            if response.state == Recognition::Checking {
                response.state = if self.session.declared.is_some() && !self.missed_bytes {
                    Recognition::NoQuery
                } else {
                    Recognition::InsufficientLog
                };
            }
        }
        self.session
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct History {
    latest: Option<Session>,
    verified: [Option<Session>; 2],
}

impl History {
    fn record(&mut self, session: Session) {
        for (index, response) in session.responses.iter().enumerate() {
            if matches!(
                response.state,
                Recognition::Recognized | Recognition::NotRecognized
            ) {
                self.verified[index] = Some(session.clone());
            }
        }
        self.latest = Some(session);
    }
}

// This local history only limits what may be carried forward. It must
// never populate the new runtime's live responses or its last-confirmed UI.
pub(crate) fn prior_lmb_profile(root: &Path) -> [bool; 2] {
    let Some(history) = fs::read(root.join("edition-sessions.json")).ok()
        .and_then(|b| serde_json::from_slice::<BTreeMap<String, History>>(&b).ok())
        .and_then(|mut map| map.remove(crate::ultimate::LMB_081))
    else { return [false; 2] };
    std::array::from_fn(|i| history.verified[i].as_ref().is_some_and(|session|
        session.sha == crate::ultimate::LMB_081 &&
        session.responses[i].state == Recognition::Recognized &&
        session.responses[i].at.is_some()))
}

#[derive(Default)]
struct Service {
    active: Option<Running>,
    history: BTreeMap<String, History>,
    loaded_from: Option<PathBuf>,
}

impl Service {
    fn load(&mut self, root: &Path) {
        if self.loaded_from.as_deref() == Some(root) {
            return;
        }
        self.history = fs::read(root.join("edition-sessions.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        self.loaded_from = Some(root.to_path_buf());
    }
}

fn service() -> &'static Mutex<Service> {
    static SERVICE: OnceLock<Mutex<Service>> = OnceLock::new();
    SERVICE.get_or_init(|| Mutex::new(Service::default()))
}

pub(crate) fn start(root: &Path, log: PathBuf, stamp: u128, pid: u32, sha: &str, identity: Option<&str>, requested: Option<[bool; 2]>) {
    if identity.is_none() {
        return;
    }
    let Ok(mut service) = service().lock() else {
        return;
    };
    service.load(root);
    service.active = Some(Running {
        session: Session {
            id: stamp.to_string(),
            pid,
            sha: sha.to_string(),
            runtime: identity.map(str::to_owned),
            declared: None,
            requested,
            responses: std::array::from_fn(|_| Observation {
                state: Recognition::Checking,
                at: None,
            }),
        },
        log,
        offset: 0,
        partial: Vec::new(),
        missed_bytes: false,
    });
}

pub(crate) fn finish(root: &Path, pid: u32) {
    let Ok(mut service) = service().lock() else {
        return;
    };
    if service
        .active
        .as_ref()
        .is_none_or(|active| active.session.pid != pid)
    {
        return;
    }
    let Some(active) = service.active.take() else {
        return;
    };
    let session = active.finish();
    service
        .history
        .entry(session.sha.clone())
        .or_default()
        .record(session);
    if let Ok(bytes) = serde_json::to_vec_pretty(&service.history) {
        let _ = crate::atomic_write(&root.join("edition-sessions.json"), &bytes);
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Status {
    pub edition: &'static str,
    pub edition_evidence: &'static str,
    pub version: Option<String>,
    pub live: bool,
    pub rights: &'static str,
    pub resources: &'static str,
    pub session: Option<Session>,
    pub last_confirmed: [Option<Session>; 2],
    pub packs: [Observation; 2],
}

fn edition(response: Recognition) -> &'static str {
    match response {
        Recognition::Recognized => "ultimate",
        Recognition::NotRecognized => "standard",
        Recognition::Checking => "checking",
        _ => "unknown",
    }
}

pub(crate) fn status(root: &Path, sha: &str, incompatible: bool) -> Status {
    let mut current = None;
    let mut live = false;
    let mut last_confirmed = Default::default();
    if let Ok(mut service) = service().lock() {
        service.load(root);
        let history = service.history.get(sha).cloned().unwrap_or_default();
        last_confirmed = history.verified;
        if let Some(active) = service
            .active
            .as_mut()
            .filter(|active| active.session.sha == sha)
        {
            active.sample();
            current = Some(active.session.clone());
            live = true;
        } else {
            current = history.latest;
        }
    }
    let packs = current
        .as_ref()
        .map(|session| session.responses.clone())
        .unwrap_or_else(|| {
            std::array::from_fn(|_| Observation {
                state: if incompatible {
                    Recognition::Incompatible
                } else {
                    Recognition::Unverified
                },
                at: None,
            })
        });
    Status {
        edition: edition(packs[0].state),
        edition_evidence: "store_response_only",
        version: current.as_ref().and_then(|session| session.runtime.clone()).or_else(|| version(sha).map(str::to_owned)),
        live,
        rights: "unverified_offline",
        resources: "unverified",
        session: current,
        last_confirmed,
        packs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, Cursor};

    #[test]
    fn moonshot_requests_are_distinct_from_observed_results() {
        let mut states: [Observation; 2] = Default::default();
        for (expected, index) in [(true,1usize), (false,0)] {
            let line = format!("2026-12-26T17:15:00Z INFO larp_hle::modules::xstore: store: durable licence asked store_id=\"{}\" owned={expected}",PRODUCTS[index]);
            let (pos, row) = probe(&line).unwrap();
            assert_eq!(pos,index);
            states[pos]=row;
            if index==1 { assert_eq!(states[0].state,Recognition::Unverified); }
        }
        assert_eq!(states[0].state, Recognition::NotRecognized);
        assert_eq!(states[1].state, Recognition::Recognized);
    }
    #[test]
    fn moonshot_negative_reply_is_explicit() {
        let line = format!("INFO larp_hle::modules::xstore: store: durable licence asked, not owned store_id=\"{}\"",PRODUCTS[0]);
        assert_eq!(probe(&line).unwrap().1.state,Recognition::NotRecognized);
        assert!(probe(&line.replace("xstore", "other")).is_none());
    }
    #[test]
    fn only_a_matching_runtime_and_explicit_queries_can_resolve_a_pack() {
        let log = format!("{PREFIX}{VODKA_071}\n\x1b[2m2026-12-14T08:03:00Z\x1b[0m INFO larp_hle::modules::xstore: {QUERY}store_id={} owned=false\n", PRODUCTS[1]);
        assert!(read_log(Cursor::new(&log).lines(), "wrong-sha").is_none());
        let [ultimate, vintage] = read_log(Cursor::new(&log).lines(), VODKA_071).unwrap();
        assert_eq!(ultimate.state, Recognition::Unverified);
        assert_eq!(vintage.state, Recognition::NotRecognized);
        assert_eq!(vintage.at.as_deref(), Some("2026-12-14T08:03:00Z"));
    }

    #[test]
    fn edition_needs_an_explicit_ultimate_response() {
        assert_eq!(edition(Recognition::Checking), "checking");
        assert_eq!(edition(Recognition::NoQuery), "unknown");
        assert_eq!(edition(Recognition::InsufficientLog), "unknown");
        assert_eq!(edition(Recognition::NotRecognized), "standard");
        assert_eq!(edition(Recognition::Recognized), "ultimate");
    }

    #[test]
    fn startup_burst_keeps_early_and_late_replies() {
        let root = std::env::temp_dir().join(format!("mzz-burst-{}.log", std::process::id()));
        let mut file = fs::File::create(&root).unwrap();
        writeln!(file, "{PREFIX}{VODKA_071}").unwrap();
        writeln!(file, "INFO larp_hle::modules::xstore: {QUERY}store_id={} owned=false", PRODUCTS[0]).unwrap();
        file.write_all(&b"render message\n".repeat(90000)).unwrap();
        writeln!(file, "INFO larp_hle::modules::xstore: {QUERY}store_id={} owned=false", PRODUCTS[1]).unwrap();
        drop(file);
        let mut active = Running {
            session: Session {
                id: "1".into(),
                pid: 123,
                sha: VODKA_071.into(),
                runtime: None,
                declared: None,
                requested: None,
                responses: std::array::from_fn(|_| Observation {
                    state: Recognition::Checking,
                    at: None,
                }),
            },
            log: root.clone(),
            offset: 0,
            partial: Vec::new(),
            missed_bytes: false,
        };
        active.sample();
        assert_eq!(active.session.responses[0].state, Recognition::NotRecognized);
        assert_eq!(active.session.responses[1].state, Recognition::Checking);
        let session = active.finish();
        assert_eq!(session.responses[1].state, Recognition::NotRecognized);
        fs::remove_file(root).unwrap();
    }

    #[test]
    #[ignore = "requires two archived session logs"]
    fn replay_archived_sessions() {
        for (key, expected) in [("MZZ_TEST_OLD_LOG", Recognition::Recognized),
                                ("MZZ_TEST_CURRENT_LOG", Recognition::NotRecognized)] {
            let root = PathBuf::from(std::env::var_os(key).unwrap());
            let mut active = Running {
                session: Session {
                    id: "1".into(),
                    pid: 123,
                    sha: VODKA_071.into(),
                    runtime: None,
                    declared: None,
                    requested: None,
                    responses: std::array::from_fn(|_| Observation {
                        state: Recognition::Checking,
                        at: None,
                    }),
                },
                log: root.clone(),
                offset: 0,
                partial: Vec::new(),
                missed_bytes: false,
            };
            active.sample();
            let session = active.finish();
            for reply in session.responses {
                assert_eq!(reply.state, expected);
                assert!(reply.at.is_some());
            }
        }
    }

    #[test]
    fn incremental_log_retains_partial_lines_and_records_closure() {
        let root = std::env::temp_dir().join(format!("mzz-edition-{}.log", std::process::id()));
        let mut file = fs::File::create(&root).unwrap();
        writeln!(file, "{PREFIX}{VODKA_071}").unwrap();
        writeln!(
            file,
            "INFO larp_hle::modules::xstore: store: add-ons the user owns (LARP_OWNED) owned=[]"
        )
        .unwrap();
        write!(
            file,
            "2026-12-14T08:03:00Z INFO larp_hle::modules::xstore: {QUERY}store_id={} owned=tr",
            PRODUCTS[0]
        )
        .unwrap();
        let mut active = Running {
            session: Session {
                id: "1".into(),
                pid: 123,
                sha: VODKA_071.into(),
                runtime: None,
                declared: None,
                requested: None,
                responses: std::array::from_fn(|_| Observation {
                    state: Recognition::Checking,
                    at: None,
                }),
            },
            log: root.clone(),
            offset: 0,
            partial: Vec::new(),
            missed_bytes: false,
        };
        active.sample();
        assert_eq!(active.session.responses[0].state, Recognition::Checking);
        writeln!(file, "ue").unwrap();
        let session = active.finish();
        assert_eq!(session.responses[0].state, Recognition::Recognized);
        assert_eq!(session.responses[1].state, Recognition::NoQuery);
        let mut history = History::default();
        history.record(session.clone());
        let mut later = session;
        later.responses[0].state = Recognition::InsufficientLog;
        later.id = "2".into();
        history.record(later);
        let restored: History =
            serde_json::from_slice(&serde_json::to_vec(&history).unwrap()).unwrap();
        assert_eq!(restored.latest.unwrap().id, "2");
        assert_eq!(restored.verified[0].as_ref().unwrap().id, "1");
        drop(file);
        fs::remove_file(root).unwrap();
    }
}
