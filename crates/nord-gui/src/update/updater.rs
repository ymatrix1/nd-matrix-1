//! The update state machine: worker threads for the check and the install.

use super::fetch::{self, Curl, Fetch};
use super::{Install, Release, State, UpdateSettings, Version, NO_CHECK_ENV};
use crossbeam_channel::{unbounded, Receiver, Sender, TryRecvError};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Wait before asking again for a release whose files were not uploaded yet.
///
/// ASSUMED: 15 minutes, a few checks over the time a release build takes (job limit 60 minutes,
/// `.github/workflows/release.yml`).
const RETRY_NOT_READY: Duration = Duration::from_secs(15 * 60);

enum Message {
    Checked(Result<Release, String>),
    Applied(Result<bool, String>),
}

pub struct Updater {
    pub(super) current: Version,
    pub(super) install: Install,
    pub(super) settings: UpdateSettings,
    settings_path: Option<PathBuf>,
    pub(super) state: State,
    /// Why the last check failed, when an already known version is still on offer.
    pub(super) check_error: Option<String>,
    pending: Option<Receiver<Message>>,
    /// When to ask again after [`State::NotReady`].
    retry_at: Option<Instant>,
    /// The environment allows checks nobody asked for (`NS4_NO_UPDATE_CHECK` unset).
    auto_allowed: bool,
    /// Woken when a worker thread has an answer (the app repaints only on change, D462).
    ctx: egui::Context,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Updater {
    /// The updater of this process. Starts the daily check unless switched off.
    pub fn start(ctx: egui::Context) -> Self {
        let mut updater = Self::new(
            env!("CARGO_PKG_VERSION"),
            Install::detect(),
            UpdateSettings::default_path(),
            ctx,
        );
        let disabled = std::env::var_os(NO_CHECK_ENV).is_some();
        updater.check_at_start(disabled, now(), Curl);
        updater
    }

    fn check_at_start(&mut self, disabled: bool, at: u64, net: impl Fetch + Send + 'static) {
        self.auto_allowed = !disabled;
        if !disabled && self.settings.check_due(at) {
            self.check(net);
        }
    }

    pub fn new(
        current: &str,
        install: Install,
        settings_path: Option<PathBuf>,
        ctx: egui::Context,
    ) -> Self {
        let current = Version::parse(current).expect("the crate version is MAJOR.MINOR.PATCH");
        let settings = settings_path
            .as_deref()
            .map(UpdateSettings::load)
            .unwrap_or_default();
        let mut updater = Self {
            current,
            install,
            settings,
            settings_path,
            state: State::Idle,
            check_error: None,
            pending: None,
            retry_at: None,
            auto_allowed: false,
            ctx,
        };
        if updater.settings.auto_check {
            if let Some(v) = updater.remembered() {
                updater.state = State::Available(v);
            }
        }
        updater
    }

    /// The newer version the last successful check found.
    fn remembered(&self) -> Option<Version> {
        let latest = self.settings.latest.as_deref()?;
        Version::parse(latest).filter(|v| *v > self.current)
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub(super) fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    fn save(&self) {
        if let Some(path) = &self.settings_path {
            self.settings.save(path);
        }
    }

    pub fn set_auto_check(&mut self, on: bool) {
        self.settings.auto_check = on;
        self.save();
    }

    /// Hides the notice for the version on offer; the settings keep showing it.
    pub fn dismiss(&mut self) {
        match self.state {
            State::Available(v) | State::InstallFailed(v, _) => {
                self.settings.dismissed = Some(v.to_string());
                self.save();
                self.state = State::Available(v);
            }
            _ => self.state = State::Idle,
        }
    }

    fn spawn(&mut self, work: impl FnOnce() -> Message + Send + 'static) -> bool {
        let (tx, rx): (Sender<Message>, _) = unbounded();
        let ctx = self.ctx.clone();
        let started = std::thread::Builder::new()
            .name("updater".into())
            .spawn(move || {
                let _ = tx.send(work());
                ctx.request_repaint();
            });
        match started {
            Ok(_) => self.pending = Some(rx),
            Err(e) => self.state = State::Failed(format!("could not start: {e}")),
        }
        self.pending.is_some()
    }

    /// Asks for the latest release on a worker thread.
    pub fn check(&mut self, net: impl Fetch + Send + 'static) {
        if self.pending.is_some() {
            return;
        }
        self.check_error = None;
        self.retry_at = None;
        if self.spawn(move || Message::Checked(fetch::latest_release(&net))) {
            self.state = State::Checking;
        }
    }

    /// Repeats a check that found a release without its files, once it is due; call once per
    /// frame.
    pub(super) fn check_again_if_due(&mut self, at: Instant, net: impl Fetch + Send + 'static) {
        if self.auto_allowed
            && self.settings.auto_check
            && self.retry_at.is_some_and(|due| at >= due)
        {
            self.check(net);
        }
    }

    /// Downloads, verifies and applies the newest release, at least the one on offer.
    pub fn update(&mut self, net: impl Fetch + Send + 'static) {
        let (State::Available(version) | State::InstallFailed(version, _)) = self.state else {
            return;
        };
        if self.install == Install::Manual || self.pending.is_some() {
            return;
        }
        // never the shared temp folder: another user could swap the file before it runs
        let Some(dir) = self.settings_path.as_deref().and_then(|p| p.parent()) else {
            let why = "there is no per-user folder for the download";
            self.state = State::InstallFailed(version, why.into());
            return;
        };
        let dir = dir.join("updates");
        let install = self.install.clone();
        let work = move || Message::Applied(fetch::install_latest(&net, &install, version, &dir));
        if self.spawn(work) {
            self.state = State::Downloading(version);
        }
    }

    /// Takes a finished worker's answer; call once per frame.
    pub fn poll(&mut self) {
        let Some(rx) = &self.pending else {
            return;
        };
        let message = match rx.try_recv() {
            Ok(m) => m,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.state = State::Failed("the update stopped unexpectedly".into());
                return;
            }
        };
        self.pending = None;
        self.state = match message {
            Message::Checked(Ok(release))
                if release.version > self.current
                    && !self.install.is_ready(&release, std::env::consts::OS) =>
            {
                // Neither `last_check` nor `latest` is kept, so the next start asks again. An
                // older version on offer goes too: only the latest release can be installed.
                self.settings.latest = None;
                self.save();
                self.retry_at = Some(Instant::now() + RETRY_NOT_READY);
                State::NotReady
            }
            Message::Checked(Ok(release)) => {
                let version = release.version;
                self.settings.last_check = now();
                self.settings.latest = Some(version.to_string());
                self.save();
                if version > self.current {
                    State::Available(version)
                } else {
                    State::UpToDate
                }
            }
            Message::Checked(Err(e)) => match self.remembered() {
                Some(v) => {
                    self.check_error = Some(e);
                    State::Available(v)
                }
                None => State::Failed(e),
            },
            Message::Applied(Ok(quit)) => State::Applied { quit },
            Message::Applied(Err(e)) => match self.state {
                State::Downloading(v) => State::InstallFailed(v, e),
                _ => State::Failed(e),
            },
        };
    }
}

#[cfg(test)]
mod tests {
    use super::super::fetch::tests::FakeNet;
    use super::super::release;
    use super::*;

    fn answer(tag: &str, names: &[String]) -> FakeNet {
        let assets: Vec<String> = names
            .iter()
            .map(|n| {
                format!(
                    r#"{{"name":"{n}","browser_download_url":"https://github.com/{}/releases/download/{tag}/{n}"}}"#,
                    release::REPO
                )
            })
            .collect();
        FakeNet(vec![(
            release::latest_url(),
            format!(r#"{{"tag_name":"{tag}","assets":[{}]}}"#, assets.join(",")).into_bytes(),
        )])
    }

    /// A release with the files of every platform.
    fn latest(tag: &str) -> FakeNet {
        let v = tag.trim_start_matches('v');
        let mut names = vec!["SHA256SUMS.txt".to_string()];
        for file in [
            "linux-x86_64.tar.gz",
            "windows-x86_64.zip",
            "macos-arm64.tar.gz",
            "macos-x86_64.tar.gz",
        ] {
            names.push(format!("nd-matrix-1-v{v}-{file}"));
        }
        answer(tag, &names)
    }

    /// A release published before its build attached anything.
    fn empty(tag: &str) -> FakeNet {
        answer(tag, &[])
    }

    fn finish(updater: &mut Updater) {
        for _ in 0..500 {
            updater.poll();
            if updater.pending.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the worker did not answer");
    }

    fn updater(install: Install, path: Option<PathBuf>) -> Updater {
        Updater::new("0.1.0", install, path, egui::Context::default())
    }

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("nd-updater-{name}-{}", std::process::id()))
            .join("update.json")
    }

    fn v(text: &str) -> Version {
        Version::parse(text).expect(text)
    }

    #[test]
    fn a_newer_release_is_offered_and_remembered() {
        let path = scratch("offer");
        let newer = v("0.2.0");

        let mut u = updater(Install::Manual, Some(path.clone()));
        assert_eq!(u.state(), &State::Idle);
        u.check(latest("v0.2.0"));
        assert_eq!(u.state(), &State::Checking);
        finish(&mut u);
        assert_eq!(u.state(), &State::Available(newer));
        u.update(latest("v0.2.0"));
        assert_eq!(u.state(), &State::Available(newer), "updated by hand");

        let mut again = updater(Install::Manual, Some(path.clone()));
        assert_eq!(again.state(), &State::Available(newer), "without a request");
        again.check(FakeNet(vec![]));
        finish(&mut again);
        assert_eq!(again.state(), &State::Available(newer), "offline keeps it");
        assert!(again
            .check_error
            .as_deref()
            .is_some_and(|e| e.contains("404")));
        again.dismiss();
        assert_eq!(
            UpdateSettings::load(&path).dismissed.as_deref(),
            Some("0.2.0")
        );
        again.set_auto_check(false);
        assert_eq!(updater(Install::Manual, Some(path)).state(), &State::Idle);
    }

    #[test]
    fn the_start_up_check_obeys_the_switch_and_the_variable() {
        let mut u = updater(Install::Manual, None);
        u.check_at_start(true, u64::MAX, latest("v0.2.0"));
        assert_eq!(u.state(), &State::Idle, "NS4_NO_UPDATE_CHECK");
        u.settings.auto_check = false;
        u.check_at_start(false, u64::MAX, latest("v0.2.0"));
        assert_eq!(u.state(), &State::Idle, "switched off");
        u.settings.auto_check = true;
        u.check_at_start(false, u64::MAX, latest("v0.2.0"));
        assert_eq!(u.state(), &State::Checking);
        finish(&mut u);
    }

    #[test]
    fn an_old_release_and_a_failed_request_are_reported() {
        let mut u = updater(Install::Manual, None);
        u.check(latest("v0.1.0"));
        finish(&mut u);
        assert_eq!(u.state(), &State::UpToDate);
        u.check(FakeNet(vec![]));
        finish(&mut u);
        assert!(matches!(u.state(), State::Failed(e) if e.contains("404")));
        u.dismiss();
        assert_eq!(u.state(), &State::Idle);
    }

    #[test]
    fn a_stale_notice_takes_the_newest_release_and_a_failure_stays_on_offer() {
        let mut u = updater(Install::WindowsSetup, Some(scratch("stale")));
        u.state = State::Available(v("0.2.0"));
        u.update(empty("v0.3.0"));
        assert!(matches!(u.state(), State::Downloading(_)));
        finish(&mut u);
        let State::InstallFailed(version, e) = u.state().clone() else {
            panic!("{:?}", u.state());
        };
        assert_eq!(version, v("0.2.0"));
        assert!(e.contains("v0.3.0-windows"), "{e}");
        u.update(empty("v0.1.5"));
        finish(&mut u);
        assert!(
            matches!(u.state(), State::InstallFailed(_, e) if e.contains("no longer")),
            "retry is possible and never goes backwards: {:?}",
            u.state()
        );
    }

    #[test]
    fn a_release_without_files_is_not_offered_and_is_asked_for_again() {
        let path = scratch("empty");
        let mut u = updater(Install::Manual, Some(path.clone()));
        u.check_at_start(false, u64::MAX, latest("v0.2.0"));
        finish(&mut u);
        u.check(empty("v0.3.0"));
        finish(&mut u);
        assert_eq!(u.state(), &State::NotReady);
        let saved = UpdateSettings::load(&path);
        assert_eq!(saved.latest, None, "nothing to offer at the next start");

        let now = Instant::now();
        u.check_again_if_due(now, latest("v0.3.0"));
        assert!(!u.is_busy(), "not due yet");
        u.check_again_if_due(now + RETRY_NOT_READY, latest("v0.3.0"));
        assert!(u.is_busy());
        finish(&mut u);
        assert_eq!(u.state(), &State::Available(v("0.3.0")));
    }

    #[test]
    fn no_retry_when_automatic_checks_are_off() {
        let mut u = updater(Install::Manual, None);
        u.check_at_start(true, u64::MAX, latest("v0.2.0"));
        u.check(empty("v0.2.0"));
        finish(&mut u);
        u.check_again_if_due(Instant::now() + RETRY_NOT_READY, latest("v0.2.0"));
        assert!(!u.is_busy());
        assert_eq!(u.state(), &State::NotReady);
    }

    #[test]
    fn without_a_per_user_folder_nothing_is_downloaded() {
        let mut u = updater(Install::WindowsSetup, None);
        u.state = State::Available(v("0.2.0"));
        u.update(latest("v0.2.0"));
        assert!(!u.is_busy());
        assert!(matches!(u.state(), State::InstallFailed(_, e) if e.contains("folder")));
    }
}
