//! Isolated end-to-end D-Bus integration tests against a private `dbus-daemon`.
//!
//! Never touches the user's real session bus, HOME, or configuration.

use std::future::poll_fn;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::pin::Pin;
use std::process::{Child, Command, Stdio};

use tempfile::TempDir;
use zbus::Connection;
use zbus::connection::Builder;
use zbus::export::futures_core::Stream;
use zbus::fdo::{DBusProxy, NameOwnerChangedStream};

const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.gigas";

#[cfg(feature = "filechooser")]
const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
#[cfg(feature = "filechooser")]
const FILECHOOSER_IFACE: &str = "org.freedesktop.impl.portal.FileChooser";
#[cfg(feature = "filechooser")]
const REQUEST_IFACE: &str = "org.freedesktop.impl.portal.Request";

struct PrivateBus {
    _dir: TempDir,
    address: String,
    child: Child,
}

impl PrivateBus {
    fn start() -> Self {
        let dir = tempfile::tempdir().expect("tempdir for private dbus");
        let socket_path = dir.path().join("bus");
        let bind_addr = format!("unix:path={}", socket_path.display());

        let mut child = Command::new("dbus-daemon")
            .args([
                "--session",
                "--nofork",
                "--nopidfile",
                "--address",
                &bind_addr,
                "--print-address",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn private dbus-daemon");

        let stdout = child.stdout.take().expect("dbus-daemon stdout");
        let mut reader = BufReader::new(stdout);
        let mut address = String::new();
        reader
            .read_line(&mut address)
            .expect("read dbus-daemon address");
        let address = address.trim().to_string();
        assert!(
            !address.is_empty(),
            "dbus-daemon did not print a valid address"
        );

        Self {
            _dir: dir,
            address,
            child,
        }
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct PortalGuard(Child);

impl PortalGuard {
    fn spawn(home: &Path, bus_address: &str, extra_args: &[&str]) -> Self {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_xdg-desktop-portal-gigas"));
        cmd.args(["--bus-address", bus_address])
            .args(extra_args)
            .env_clear()
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_STATE_HOME", home.join(".local/state"))
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        Self(cmd.spawn().expect("spawn xdg-desktop-portal-gigas"))
    }
}

impl Drop for PortalGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn wait_for_owner_change(stream: &mut NameOwnerChangedStream, name: &str) {
    loop {
        let next = poll_fn(|cx| Pin::new(&mut *stream).poll_next(cx)).await;
        let Some(signal) = next else {
            panic!("NameOwnerChanged stream closed before {name} appeared");
        };
        if let Ok(args) = signal.args()
            && args.name.as_str() == name
            && !args.new_owner.is_none()
        {
            return;
        }
    }
}

#[test]
fn daemon_registers_bus_name_and_supports_replace() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");

    rt.block_on(async {
        let bus = PrivateBus::start();
        let home = tempfile::tempdir().expect("tempdir");

        let conn: Connection = Builder::address(bus.address.as_str())
            .build()
            .await
            .expect("client connect");
        let dbus = DBusProxy::new(&conn).await.expect("dbus proxy");
        let mut changes = dbus
            .receive_name_owner_changed()
            .await
            .expect("watch NameOwnerChanged");

        let mut first = PortalGuard::spawn(home.path(), &bus.address, &["--no-config"]);
        wait_for_owner_change(&mut changes, BUS_NAME).await;
        assert!(
            dbus.name_has_owner(BUS_NAME.try_into().unwrap())
                .await
                .expect("name_has_owner")
        );

        // Launch a second instance with --replace; the first must exit cleanly with code 0.
        let _second = PortalGuard::spawn(home.path(), &bus.address, &["--no-config", "--replace"]);
        wait_for_owner_change(&mut changes, BUS_NAME).await;

        let first_status = first.0.wait().expect("wait for first daemon");
        assert!(
            first_status.success(),
            "replaced daemon should exit 0, got {first_status:?}"
        );
    });
}

#[cfg(feature = "filechooser")]
mod filechooser_dbus {
    use std::collections::HashMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use zbus::{OwnedObjectPath, OwnedVariant, Proxy, Variant};

    use super::*;

    fn ov<T: Into<Variant<'static>>>(v: T) -> OwnedVariant {
        v.into().try_into_owned().expect("owned variant")
    }

    #[test]
    fn dbus_open_save_and_save_files_end_to_end() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");

        rt.block_on(async {
            let bus = PrivateBus::start();
            let home = tempfile::tempdir().expect("tempdir");
            let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
            fs::create_dir_all(&app_cfg).expect("mkdir cfg");

            // Copy the real examples/chooser.sh and drive it via XDP_GIGAS_CUSTOM_CMD so
            // the shipped example template is exercised end-to-end over D-Bus.
            let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let chooser_path = app_cfg.join("chooser.sh");
            fs::copy(repo_root.join("examples/chooser.sh"), &chooser_path).expect("copy example");
            fs::set_permissions(&chooser_path, fs::Permissions::from_mode(0o755)).expect("chmod");

            let work = home.path().join("work");
            fs::create_dir(&work).expect("mkdir work");
            let sample_a = work.join("file one.txt");
            let sample_b = work.join("two#2.txt");
            fs::write(&sample_a, "a").expect("write a");
            fs::write(&sample_b, "b").expect("write b");

            let batch_dir = home.path().join("batch");
            fs::create_dir(&batch_dir).expect("mkdir batch");
            fs::write(batch_dir.join("dup.txt"), "existing").expect("seed collision");

            // Custom handler script invoked by examples/chooser.sh.
            let handler = home.path().join("handler.sh");
            fs::write(
                &handler,
                format!(
                    r#"#!/bin/sh
set -eu
case "$XDP_GIGAS_TITLE" in
  "Open Multiple")
    printf '%s\n%s\n' "{a}" "{b}" > "$XDP_GIGAS_OUT"
    ;;
  "Cancel Me")
    : > "$XDP_GIGAS_OUT"
    ;;
  "Save Keep Help")
    printf '%s\n' "$XDP_GIGAS_PATH" > "$XDP_GIGAS_OUT"
    ;;
  "Save Batch")
    printf '%s\n' "{batch}" > "$XDP_GIGAS_OUT"
    ;;
  *)
    exit 3
    ;;
esac
"#,
                    a = sample_a.display(),
                    b = sample_b.display(),
                    batch = batch_dir.display(),
                ),
            )
            .expect("write handler");
            fs::set_permissions(&handler, fs::Permissions::from_mode(0o755)).expect("chmod");

            fs::write(
                app_cfg.join("config.toml"),
                format!(
                    r#"
log_level = "debug"

[filechooser]
script = "chooser.sh"
default_dir = "{home}"
open_mode = "suggested"
save_mode = "suggested"
create_help_file = true

[filechooser.env]
XDP_GIGAS_CUSTOM_CMD = "{handler}"
"#,
                    home = home.path().display(),
                    handler = handler.display(),
                ),
            )
            .expect("write config.toml");

            let conn: Connection = Builder::address(bus.address.as_str())
                .build()
                .await
                .expect("client connect");
            let dbus = DBusProxy::new(&conn).await.expect("dbus proxy");
            let mut changes = dbus
                .receive_name_owner_changed()
                .await
                .expect("watch NameOwnerChanged");

            let _daemon = PortalGuard::spawn(home.path(), &bus.address, &[]);
            wait_for_owner_change(&mut changes, BUS_NAME).await;

            let proxy = Proxy::new(&conn, BUS_NAME, OBJECT_PATH, FILECHOOSER_IFACE)
                .await
                .expect("portal proxy");

            // 1. OpenFile (multiple)
            let mut open_opts = HashMap::new();
            open_opts.insert("multiple".to_string(), ov(true));
            open_opts.insert(
                "current_folder".to_string(),
                ov(format!("{}\0", work.display()).into_bytes()),
            );
            let handle1 = OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/1/t1")
                .expect("path");
            let (code, results): (u32, HashMap<String, OwnedVariant>) = proxy
                .call(
                    "OpenFile",
                    &(handle1, "org.test.App", "", "Open Multiple", open_opts),
                )
                .await
                .expect("OpenFile call");
            assert_eq!(code, 0);
            let uris =
                Vec::<String>::try_from(results.get("uris").expect("uris").try_clone().unwrap())
                    .expect("uris array");
            assert_eq!(uris.len(), 2);
            assert!(uris[0].ends_with("/file%20one.txt"));
            assert!(uris[1].ends_with("/two%232.txt"));

            // 2. OpenFile cancelled (empty output)
            let handle2 = OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/1/t2")
                .expect("path");
            let empty_opts: HashMap<String, OwnedVariant> = HashMap::new();
            let (cancel_code, cancel_res): (u32, HashMap<String, OwnedVariant>) = proxy
                .call(
                    "OpenFile",
                    &(handle2, "org.test.App", "", "Cancel Me", empty_opts),
                )
                .await
                .expect("Cancel OpenFile");
            assert_eq!(cancel_code, 1);
            assert!(cancel_res.is_empty());

            // 3. SaveFile keeping generated help placeholder
            let mut save_opts = HashMap::new();
            save_opts.insert("current_name".to_string(), ov("saved.txt"));
            save_opts.insert(
                "current_folder".to_string(),
                ov(format!("{}\0", work.display()).into_bytes()),
            );
            let handle3 = OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/1/t3")
                .expect("path");
            let (save_code, save_res): (u32, HashMap<String, OwnedVariant>) = proxy
                .call(
                    "SaveFile",
                    &(handle3, "org.test.App", "", "Save Keep Help", save_opts),
                )
                .await
                .expect("SaveFile");
            assert_eq!(save_code, 0);
            let save_uris =
                Vec::<String>::try_from(save_res.get("uris").expect("uris").try_clone().unwrap())
                    .expect("uris");
            assert_eq!(save_uris.len(), 1);
            assert!(save_uris[0].ends_with("/work/saved.txt"));
            assert!(work.join("saved.txt").exists());

            // 4. SaveFiles batch into directory with traversal sanitization + collision avoidance
            let mut batch_opts = HashMap::new();
            batch_opts.insert(
                "files".to_string(),
                ov(vec![b"../dup.txt\0".to_vec(), b"fresh.txt\0".to_vec()]),
            );
            let handle4 = OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/1/t4")
                .expect("path");
            let (batch_code, batch_res): (u32, HashMap<String, OwnedVariant>) = proxy
                .call(
                    "SaveFiles",
                    &(handle4, "org.test.App", "", "Save Batch", batch_opts),
                )
                .await
                .expect("SaveFiles");
            assert_eq!(batch_code, 0);
            let batch_uris =
                Vec::<String>::try_from(batch_res.get("uris").expect("uris").try_clone().unwrap())
                    .expect("uris");
            assert_eq!(batch_uris.len(), 2);
            assert!(batch_uris[0].ends_with("/batch/dup_1.txt"));
            assert!(batch_uris[1].ends_with("/batch/fresh.txt"));
        });
    }

    #[test]
    fn dbus_request_close_cancels_running_chooser_immediately() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");

        rt.block_on(async {
            let bus = PrivateBus::start();
            let home = tempfile::tempdir().expect("tempdir");
            let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
            fs::create_dir_all(&app_cfg).expect("mkdir cfg");

            let marker = home.path().join("chooser_started");
            let script = app_cfg.join("chooser.sh");
            fs::write(
                &script,
                format!("#!/bin/sh\n: > '{}'\nexec sleep 60\n", marker.display()),
            )
            .expect("write blocking script");
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");

            let conn: Connection = Builder::address(bus.address.as_str())
                .build()
                .await
                .expect("client connect");
            let dbus = DBusProxy::new(&conn).await.expect("dbus proxy");
            let mut changes = dbus
                .receive_name_owner_changed()
                .await
                .expect("watch NameOwnerChanged");

            let _daemon = PortalGuard::spawn(home.path(), &bus.address, &[]);
            wait_for_owner_change(&mut changes, BUS_NAME).await;

            let req_path =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/9/c1")
                    .expect("handle");
            let req_path_close = req_path.clone();

            let conn_call = conn.clone();
            let open_task = tokio::spawn(async move {
                let proxy = Proxy::new(&conn_call, BUS_NAME, OBJECT_PATH, FILECHOOSER_IFACE)
                    .await
                    .expect("portal proxy");
                let opts: HashMap<String, OwnedVariant> = HashMap::new();
                proxy
                    .call::<_, _, (u32, HashMap<String, OwnedVariant>)>(
                        "OpenFile",
                        &(req_path, "org.test.Cancel", "", "Long Chooser", opts),
                    )
                    .await
                    .expect("OpenFile reply")
            });

            // Wait deterministically until the chooser script creates its marker file.
            while !marker.exists() {
                tokio::task::yield_now().await;
            }

            let req_proxy = Proxy::new(&conn, BUS_NAME, req_path_close, REQUEST_IFACE)
                .await
                .expect("request proxy");
            req_proxy
                .call::<_, _, ()>("Close", &())
                .await
                .expect("Request.Close");

            let (code, res) = open_task.await.expect("join open task");
            assert_eq!(code, 1, "Request.Close must yield Cancelled (1)");
            assert!(res.is_empty());
        });
    }
}
