// Copyright (C) 2026 ItsAlphaNeon
// SPDX-License-Identifier: GPL-3.0-or-later
// This file is part of Lemon Studio: https://github.com/ItsAlphaNeon/Lemon-Studio
// Changed in 2026 by DJ Candilix for Candilix Studio.

//! Tells the user when a newer Candilix Studio is on candilix.co.uk. It never downloads or installs anything by itself.
//!
//! 1. At start (General ▸ Updates ▸ Automatically check for updates), at most once a day, or from HELP ▸ Check for
//!    updates, it reads one small public list of versions. Nothing about the user or their music is sent.
//! 2. A newer version is offered in a message box that lists what was fixed in every version since this one, before
//!    anything is downloaded: Download (opens the page in the browser), Skip this version, Later.
//!    The box waits until nothing plays or records and no other dialog is open.
//!
//! The list is read by the system's own `curl` (part of Windows since 2018) on a thread of its own; the answer is
//! picked up by `App::update_tick`. `CANDILIX_NO_UPDATE_CHECK=1` turns the check at start off; `CANDILIX_UPDATE_LIST`
//! reads another list (tests). Whatever a list says, Download only ever opens `PAGE`.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;

use crate::version::VERSION;

const LIST: &str = "https://raw.githubusercontent.com/malsys66-bit/candilix/website/public/versions.json";
pub const PAGE: &str = "https://candilix.co.uk/studio";
/// The most fixes the message box lists; the rest are on candilix.co.uk/updates.
const MOST_FIXES: usize = 12;
const NO_CHECK: &str = "CANDILIX_NO_UPDATE_CHECK";
const OTHER_LIST: &str = "CANDILIX_UPDATE_LIST";
const SKIPPED_KEY: &str = "update_skipped_version";
const CHECKED_KEY: &str = "update_last_check";
/// A little under a day, so that someone who starts at the same time each day is told each day.
const PAUSE: u64 = 20 * 3600;

/// What was fixed or added in one version.
#[derive(Debug, Clone, PartialEq)]
pub struct Notes {
    pub version: String,
    pub fixes: Vec<String>,
}

/// A newer version.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub version: String,
    /// What changed, in a line (may be empty).
    pub what: String,
    /// Every version newer than this one, newest first.
    pub notes: Vec<Notes>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Found(Found),
    /// This is the newest version, and what was fixed in it (may be empty).
    Current(Vec<Notes>),
    Failed(String),
}

/// The numbers of a version such as 1.2.10; None for anything else.
fn numbers(v: &str) -> Option<[u32; 4]> {
    let parts: Vec<&str> = v.split('.').collect();
    if !(2..=4).contains(&parts.len()) || parts.iter().any(|p| p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let mut n = [0; 4];
    for (to, p) in n.iter_mut().zip(&parts) {
        *to = p.parse().ok()?;
    }
    Some(n)
}

fn line(v: &serde_json::Value) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_string()
}

/// The fixes of the versions `wanted` picks, newest first. An entry that isn't right is left out.
fn notes(entry: &serde_json::Value, wanted: impl Fn([u32; 4]) -> bool) -> Vec<Notes> {
    let mut all: Vec<([u32; 4], Notes)> = Vec::new();
    for h in entry["history"].as_array().into_iter().flatten().take(200) {
        let Some(version) = h["version"].as_str() else { continue };
        let Some(n) = numbers(version).filter(|n| wanted(*n)) else { continue };
        let fixes: Vec<String> = h["fixes"].as_array().into_iter().flatten().map(line).filter(|f| !f.is_empty()).collect();
        if !fixes.is_empty() {
            all.push((n, Notes { version: version.to_string(), fixes }));
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all.into_iter().map(|(_, n)| n).collect()
}

/// What the list says, for someone who has version `mine`.
pub fn read_list(text: &str, mine: &str) -> Event {
    let bad = || Event::Failed("the list of versions could not be read".into());
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return bad() };
    let entry = &v["studio"];
    let Some(version) = entry["version"].as_str() else { return bad() };
    let (Some(new), Some(old)) = (numbers(version), numbers(mine)) else { return bad() };
    if new <= old {
        return Event::Current(notes(entry, |n| n == old));
    }
    Event::Found(Found { version: version.to_string(), what: line(&entry["new"]), notes: notes(entry, |n| n > old && n <= new) })
}

/// The system's curl, by its full path on Windows so that nothing else of that name is started.
fn curl() -> PathBuf {
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        return PathBuf::from(root).join("System32").join("curl.exe");
    }
    PathBuf::from("curl")
}

fn fetch(list: &str) -> Result<String, String> {
    if !list.starts_with("https://") {
        return std::fs::read_to_string(list).map_err(|e| e.to_string());
    }
    let mut cmd = Command::new(curl());
    cmd.args(["-q", "-sS", "--fail", "--proto", "=https", "--connect-timeout", "6", "--max-time", "12", "--max-filesize", "65536", list]);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("no answer").trim().to_string());
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Whether the last check was long enough ago (a clock set back counts as long ago).
fn due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|l| l > now || now - l >= PAUSE)
}

#[derive(Default)]
pub struct Updates {
    rx: Option<mpsc::Receiver<Event>>,
    /// HELP ▸ Check for updates asked: the outcome is told even when there is nothing new, a skipped version is offered
    /// again, and the box does not wait for the music to stop.
    pub asked: bool,
    offer: Option<Found>,
}

impl Updates {
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// Reads the list on a thread of its own.
    pub fn start(&mut self) -> Result<(), String> {
        let list = std::env::var(OTHER_LIST).ok().filter(|l| !l.is_empty()).unwrap_or_else(|| LIST.into());
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("update".into())
            .spawn(move || {
                let answer = match fetch(&list) {
                    Ok(text) => read_list(&text, VERSION),
                    Err(e) => Event::Failed(e),
                };
                let _ = tx.send(answer);
                crate::wake_ui();
            })
            .map_err(|e| e.to_string())?;
        self.rx = Some(rx);
        Ok(())
    }

    /// The answer, once.
    fn poll(&mut self) -> Option<Event> {
        let answer = match self.rx.as_ref()?.try_recv() {
            Ok(e) => e,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Event::Failed("the check ended without an answer".into()),
        };
        self.rx = None;
        Some(answer)
    }

    pub fn skipped() -> Option<String> {
        crate::settings_file::get(SKIPPED_KEY).filter(|v| !v.is_empty())
    }
}

/// Adds the fixes of each version under its number.
fn list_fixes(t: &mut Vec<(String, bool)>, notes: &[Notes]) {
    let (mut left, all) = (MOST_FIXES, notes.iter().map(|n| n.fixes.len()).sum::<usize>());
    for n in notes {
        if left == 0 {
            break;
        }
        t.push(("\n\nFixed in ".into(), false));
        t.push((n.version.clone(), true));
        for f in n.fixes.iter().take(left) {
            t.push((format!("\n- {f}"), false));
        }
        left = left.saturating_sub(n.fixes.len());
    }
    if all > MOST_FIXES {
        t.push((format!("\n\nAnd {} more, listed on candilix.co.uk/updates.", all - MOST_FIXES), false));
    }
}

/// The message box's text.
pub fn offer_text(f: &Found) -> Vec<(String, bool)> {
    let mut t = vec![("Candilix Studio ".to_string(), false), (f.version.clone(), true), (format!(" is available. You have {VERSION}."), false)];
    if f.notes.is_empty() && !f.what.is_empty() {
        t.push((format!("\n\nWhat's new: {}", f.what), false));
    }
    list_fixes(&mut t, &f.notes);
    t.push(("\n\nDownload opens candilix.co.uk in your browser. Save your song and close Candilix Studio before you install.".into(), false));
    t
}

impl crate::app::App {
    /// At start, once the window's state is restored.
    pub fn update_startup(&mut self) {
        let off = std::env::var_os(NO_CHECK).is_some_and(|v| v == "1");
        let last = crate::settings_file::get(CHECKED_KEY).and_then(|v| v.parse().ok());
        if off || !crate::prefs::check(&crate::prefs::AUTO_CHECK_UPDATES) || !due(last, now()) {
            return;
        }
        if let Err(e) = self.updates.start() {
            eprintln!("Candilix Studio: update check: {e}");
        }
    }

    /// HELP ▸ Check for updates.
    pub fn check_updates_now(&mut self) {
        self.updates.asked = true;
        self.state.message = Some("Checking for updates".into());
        if !self.updates.busy() {
            if let Err(e) = self.updates.start() {
                self.update_event(Event::Failed(e));
            }
        }
    }

    fn update_event(&mut self, e: Event) {
        use crate::dialog::{spans, Answer, Kind, Msg, Then};
        let asked = self.updates.asked;
        if !matches!(e, Event::Failed(_)) {
            crate::settings_file::write(CHECKED_KEY, &now().to_string());
        }
        let text = match e {
            Event::Found(f) => {
                eprintln!("Candilix Studio: version {} is available", f.version);
                if asked || Updates::skipped().as_deref() != Some(f.version.as_str()) {
                    self.updates.offer = Some(f);
                }
                return;
            }
            Event::Current(notes) => {
                eprintln!("Candilix Studio: {VERSION} is the newest version");
                let mut t = spans(&["You have the newest version of Candilix Studio, ", VERSION, "."]);
                list_fixes(&mut t, &notes);
                t
            }
            Event::Failed(m) => {
                eprintln!("Candilix Studio: update check: {m}");
                spans(&["Candilix Studio could not check for updates. Are you online?"])
            }
        };
        self.updates.asked = false;
        // The check at start keeps quiet about these.
        if asked {
            self.state.message = None;
            self.show_msg(Msg::new(Kind::Info, "Check for updates", text, &[Answer::Ok], Then::Nothing));
        }
    }

    /// The answer, and a newer version offered once no dialog is in the way and nothing plays or records.
    pub fn update_tick(&mut self) {
        if let Some(e) = self.updates.poll() {
            self.update_event(e);
        }
        let s = &self.state.session;
        self.update_offer(s.audio_rec.is_some() || s.track_rec.is_some() || s.transport.playing());
    }

    /// `busy`: something plays or records.
    fn update_offer(&mut self, busy: bool) {
        use crate::dialog::{Answer, Kind, Msg, Then};
        if self.updates.offer.is_none() || self.modal_open() || (busy && !self.updates.asked) {
            return;
        }
        self.updates.asked = false;
        self.state.message = None;
        if let Some(f) = self.updates.offer.take() {
            let m = Msg::new(Kind::Info, "New version", offer_text(&f), &[Answer::Yes, Answer::No, Answer::Cancel], Then::Update(f))
                .labelled(&["Download", "Skip this version", "Later"]);
            self.show_msg(m);
        }
    }

    /// The message box was answered: Download (Yes), Skip this version (No) or Later (Cancel).
    pub fn update_answer(&mut self, f: Found, answer: crate::dialog::Answer) {
        use crate::dialog::Answer;
        match answer {
            Answer::Yes => self.open_web(PAGE),
            Answer::No => crate::settings_file::write(SKIPPED_KEY, &f.version),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(version: &str, new: &str) -> String {
        serde_json::json!({ "dj": { "version": "99.0" }, "studio": { "version": version, "new": new } }).to_string()
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(matches!(read_list(&list("0.1.10", ""), "0.1.9"), Event::Found(_)));
        assert!(matches!(read_list(&list("1.0", ""), "0.99.99"), Event::Found(_)));
        for same_or_older in ["0.1.9", "0.1.9.0", "0.1", "0.0.99"] {
            assert_eq!(read_list(&list(same_or_older, ""), "0.1.9"), Event::Current(vec![]), "{same_or_older}");
        }
    }

    #[test]
    fn a_broken_or_odd_list_is_refused() {
        for bad in ["", "<html>", "{}", "[]", r#"{"studio":5}"#, r#"{"studio":{"version":7}}"#] {
            assert!(matches!(read_list(bad, "0.1.0"), Event::Failed(_)), "{bad}");
        }
        for bad in ["", "9", "9..1", "9.a", "9.1.1.1.1", "9.-1", "999999.1", "9.1<b>"] {
            assert!(matches!(read_list(&list(bad, ""), "0.1.0"), Event::Failed(_)), "{bad}");
        }
        let Event::Found(f) = read_list(&list("9.1", &"a\nb".repeat(400)), "0.1.0") else { panic!("not found") };
        assert!(f.what.chars().count() <= 200 && !f.what.contains('\n'));
    }

    #[test]
    fn the_fixes_are_listed_before_the_download() {
        let text = serde_json::json!({ "studio": { "version": "0.1.4", "new": "Short line", "history": [
            { "version": "0.1.2", "fixes": ["Two A"] }, { "version": "0.1.4", "fixes": ["Four A", "", 7, "Four\nB"] },
            { "version": "0.1.3", "fixes": ["Three A"] }, { "version": "0.1.5", "fixes": ["Not out yet"] }, { "version": "x" }, 3 ] } })
        .to_string();
        let Event::Found(f) = read_list(&text, "0.1.2") else { panic!("not found") };
        let shown: String = offer_text(&f).into_iter().map(|(t, _)| t).collect();
        assert!(shown.contains("Fixed in 0.1.4\n- Four A\n- FourB\n\nFixed in 0.1.3\n- Three A"), "{shown}");
        assert!(!shown.contains("Two A") && !shown.contains("Not out yet") && !shown.contains("Short line"), "{shown}");
        assert!(shown.find("Three A") < shown.find("Download opens"), "{shown}");
        let Event::Current(n) = read_list(&text, "0.1.4") else { panic!("newest") };
        assert_eq!(n.len(), 1, "the fixes of the version in use");
        let many = Found { version: "9.1".into(), what: String::new(), notes: vec![Notes { version: "9.1".into(), fixes: vec!["x".into(); 30] }] };
        let shown: String = offer_text(&many).into_iter().map(|(t, _)| t).collect();
        assert_eq!(shown.matches("\n- x").count(), MOST_FIXES);
        assert!(shown.contains("And 18 more"), "{shown}");
    }

    #[test]
    fn it_checks_once_a_day() {
        assert!(due(None, 1_000_000));
        assert!(!due(Some(1_000_000 - 3600), 1_000_000));
        assert!(due(Some(1_000_000 - 21 * 3600), 1_000_000));
        assert!(due(Some(2_000_000), 1_000_000), "a clock set back");
    }

    #[test]
    fn a_missing_list_is_an_error() {
        assert!(fetch("/no/such/list.json").is_err());
    }

    fn shown(app: &crate::app::App) -> bool {
        app.modal_open()
    }

    #[test]
    fn a_newer_version_is_offered_and_can_be_skipped() {
        use crate::dialog::Answer;
        let mut app = crate::app::App::new(None);
        let found = Found { version: "9.1".into(), what: "New drums".into(), notes: vec![] };
        app.update_event(Event::Found(found.clone()));
        app.update_offer(true);
        assert!(!shown(&app), "it waits while a song plays");
        app.update_offer(false);
        assert!(shown(&app));
        let mut app = crate::app::App::new(None);
        app.update_answer(found.clone(), Answer::No);
        assert_eq!(Updates::skipped().as_deref(), Some("9.1"));
        app.update_event(Event::Found(found.clone()));
        app.update_tick();
        assert!(!shown(&app), "skipped");
        app.updates.asked = true;
        app.update_event(Event::Found(found));
        app.update_tick();
        assert!(shown(&app), "asked for from the menu, a skipped version is offered again");
    }

    #[test]
    fn the_check_at_start_is_quiet_when_there_is_nothing_to_say() {
        let mut app = crate::app::App::new(None);
        app.update_event(Event::Failed("offline".into()));
        assert!(!shown(&app) && crate::settings_file::get(CHECKED_KEY).is_none(), "offline: it tries again next time");
        app.update_event(Event::Current(vec![]));
        assert!(!shown(&app) && crate::settings_file::get(CHECKED_KEY).is_some());
        app.updates.asked = true;
        app.update_event(Event::Current(vec![]));
        assert!(shown(&app));
    }
}
