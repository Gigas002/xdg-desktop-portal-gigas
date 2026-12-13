//! Hand-written test fakes for `xdg-desktop-portal-gigas-app` ports (ARCHITECTURE.md §7.7).

#[cfg(any(
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
    feature = "screencast",
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "dynamiclauncher",
))]
pub fn make_executable_script(
    dir: &std::path::Path,
    name: &str,
    content: &str,
) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, content).expect("write test script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("chmod test script");
    }
    path
}

#[cfg(feature = "filechooser")]
use std::fs;
#[cfg(feature = "filechooser")]
use std::path::PathBuf;
#[cfg(feature = "filechooser")]
use std::sync::{Arc, Mutex};

#[cfg(feature = "filechooser")]
use xdg_desktop_portal_gigas_core::filechooser::ScriptInvocation;

#[cfg(feature = "filechooser")]
use crate::cancel::CancelToken;
#[cfg(feature = "filechooser")]
use crate::error::AppError;
#[cfg(feature = "filechooser")]
use crate::filechooser::runner::{RunOutcome, ScriptRunner};

/// Scripted behavior for [`FakeScriptRunner`].
#[cfg(feature = "filechooser")]
#[derive(Debug, Clone)]
pub enum FakeBehavior {
    /// Writes these absolute paths into `$XDP_GIGAS_OUT` and exits 0.
    SelectPaths(Vec<PathBuf>),
    /// Writes `$XDP_GIGAS_PATH` into `$XDP_GIGAS_OUT` and exits 0.
    SelectSuggestedPath,
    /// Leaves `$XDP_GIGAS_OUT` empty and exits 0 (simulates user cancel).
    Empty,
    /// Reports immediate cancellation.
    Cancelled,
    /// Fails with a non-zero exit code and stderr text.
    Fail {
        /// Exit code (`None` for signal).
        status: Option<i32>,
        /// Simulated stderr output.
        stderr: String,
    },
}

/// Hand-written fake [`ScriptRunner`] that records invocations and simulates script outputs.
#[cfg(feature = "filechooser")]
#[derive(Debug, Clone)]
pub struct FakeScriptRunner {
    behavior: FakeBehavior,
    recorded: Arc<Mutex<Vec<ScriptInvocation>>>,
}

#[cfg(feature = "filechooser")]
impl FakeScriptRunner {
    /// Creates a fake runner with the given behavior.
    #[must_use]
    pub fn new(behavior: FakeBehavior) -> Self {
        Self {
            behavior,
            recorded: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Returns all recorded invocations in call order.
    #[must_use]
    pub fn recorded(&self) -> Vec<ScriptInvocation> {
        self.recorded
            .lock()
            .expect("fake runner mutex poisoned")
            .clone()
    }
}

#[cfg(feature = "filechooser")]
impl ScriptRunner for FakeScriptRunner {
    fn run(
        &self,
        invocation: &ScriptInvocation,
        cancel: &CancelToken,
    ) -> Result<RunOutcome, AppError> {
        self.recorded
            .lock()
            .expect("fake runner mutex poisoned")
            .push(invocation.clone());

        if cancel.is_cancelled() {
            return Ok(RunOutcome {
                exit_code: None,
                cancelled: true,
                stderr: String::new(),
            });
        }

        let out_path = PathBuf::from(
            invocation
                .env
                .get("XDP_GIGAS_OUT")
                .expect("XDP_GIGAS_OUT must be set"),
        );

        match &self.behavior {
            FakeBehavior::SelectPaths(paths) => {
                let mut content = String::new();
                for p in paths {
                    content.push_str(&p.to_string_lossy());
                    content.push('\n');
                }
                fs::write(&out_path, content).expect("fake write out file");
                Ok(RunOutcome {
                    exit_code: Some(0),
                    cancelled: false,
                    stderr: String::new(),
                })
            }
            FakeBehavior::SelectSuggestedPath => {
                let suggested = invocation
                    .env
                    .get("XDP_GIGAS_PATH")
                    .expect("XDP_GIGAS_PATH must be set");
                let mut content = suggested.to_string_lossy().into_owned();
                content.push('\n');
                fs::write(&out_path, content).expect("fake write suggested");
                Ok(RunOutcome {
                    exit_code: Some(0),
                    cancelled: false,
                    stderr: String::new(),
                })
            }
            FakeBehavior::Empty => Ok(RunOutcome {
                exit_code: Some(0),
                cancelled: false,
                stderr: String::new(),
            }),
            FakeBehavior::Cancelled => Ok(RunOutcome {
                exit_code: None,
                cancelled: true,
                stderr: String::new(),
            }),
            FakeBehavior::Fail { status, stderr } => Ok(RunOutcome {
                exit_code: *status,
                cancelled: false,
                stderr: stderr.clone(),
            }),
        }
    }
}
