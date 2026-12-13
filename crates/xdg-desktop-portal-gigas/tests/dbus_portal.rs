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
            .env("XDG_CACHE_HOME", home.join(".cache"))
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

#[cfg(all(
    feature = "filechooser",
    feature = "screenshot",
    feature = "appchooser",
    feature = "wallpaper",
    feature = "notification",
    feature = "access",
    feature = "settings",
    feature = "inhibit",
))]
mod modular_portals_dbus {
    use std::collections::HashMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use zbus::{OwnedObjectPath, OwnedVariant, Proxy, Variant};

    use super::*;

    fn ov<T: Into<Variant<'static>>>(v: T) -> OwnedVariant {
        v.into().try_into_owned().expect("owned variant")
    }

    fn write_exec(path: &Path, content: &str) {
        fs::write(path, content).expect("write script");
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    #[test]
    fn dbus_all_modular_portals_end_to_end() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");

        rt.block_on(async {
            let bus = PrivateBus::start();
            let home = tempfile::tempdir().expect("tempdir");
            let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
            fs::create_dir_all(&app_cfg).expect("mkdir cfg");

            let notif_log = home.path().join("notif.log");
            let wallpaper_log = home.path().join("wallpaper.log");
            let inhibit_started = home.path().join("inhibit_started");
            let sample_img = home.path().join("wall.png");
            fs::write(&sample_img, "PNG").expect("write wall");

            write_exec(
                &app_cfg.join("screenshot.sh"),
                r#"#!/bin/sh
set -eu
if [ "${XDP_GIGAS_APP_ID:-}" = "org.test.Cancel" ]; then
    : > "$XDP_GIGAS_OUT"
    exit 0
fi
printf 'FAKEPNG:%s' "$XDP_GIGAS_INTERACTIVE" > "$XDP_GIGAS_IMAGE_OUT"
printf '%s\n' "$XDP_GIGAS_IMAGE_OUT" > "$XDP_GIGAS_OUT"
"#,
            );

            write_exec(
                &app_cfg.join("colorpicker.sh"),
                r#"#!/bin/sh
set -eu
printf '#ff8000\n' > "$XDP_GIGAS_OUT"
"#,
            );

            write_exec(
                &app_cfg.join("appchooser.sh"),
                r#"#!/bin/sh
set -eu
if [ "${XDP_GIGAS_TITLE:-}" = "Cancel" ]; then
    : > "$XDP_GIGAS_OUT"
    exit 0
fi
first="$(head -n 1 "$XDP_GIGAS_CHOICES_FILE")"
printf '%s.desktop\n' "$first" > "$XDP_GIGAS_OUT"
"#,
            );

            write_exec(
                &app_cfg.join("wallpaper.sh"),
                &format!(
                    r#"#!/bin/sh
set -eu
if [ "${{XDP_GIGAS_SHOW_PREVIEW:-0}}" = "1" ]; then
    printf 'cancel\n' > "$XDP_GIGAS_OUT"
    exit 0
fi
printf '%s|%s\n' "$XDP_GIGAS_SET_ON" "$XDP_GIGAS_PATH" > '{log}'
: > "$XDP_GIGAS_OUT"
"#,
                    log = wallpaper_log.display(),
                ),
            );

            write_exec(
                &app_cfg.join("notification.sh"),
                &format!(
                    r#"#!/bin/sh
set -eu
printf '%s|%s|%s|%s|%s\n' "$XDP_GIGAS_MODE" "$XDP_GIGAS_NOTIFICATION_ID" "${{XDP_GIGAS_PRIORITY:-}}" "${{XDP_GIGAS_TITLE:-}}" "${{XDP_GIGAS_ICON:-}}" >> '{log}'
"#,
                    log = notif_log.display(),
                ),
            );

            write_exec(
                &app_cfg.join("access.sh"),
                r#"#!/bin/sh
set -eu
if [ "$XDP_GIGAS_TITLE" = "Allow Me" ]; then
    printf 'grant\n' > "$XDP_GIGAS_OUT"
else
    printf 'deny\n' > "$XDP_GIGAS_OUT"
fi
"#,
            );

            write_exec(
                &app_cfg.join("settings.sh"),
                "#!/bin/sh\nset -eu\nprintf 'org.freedesktop.appearance\\tcontrast\\tu32\\t1\\n' > \"$XDP_GIGAS_OUT\"\n",
            );

            write_exec(
                &app_cfg.join("inhibit.sh"),
                &format!(
                    "#!/bin/sh\nset -eu\nprintf '%s' \"$XDP_GIGAS_FLAGS\" > '{marker}.tmp'\nmv '{marker}.tmp' '{marker}'\nexec sleep 60\n",
                    marker = inhibit_started.display(),
                ),
            );

            fs::write(
                app_cfg.join("config.toml"),
                r##"
log_level = "debug"

[filechooser]
enabled = false

[settings]
color_scheme = "dark"
accent_color = "#89b4fa"
contrast = "normal"
script = "settings.sh"

[settings.namespaces."org.gnome.desktop.interface"]
gtk-theme = "Adwaita-dark"
text-scaling-factor = 1.25
"##,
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

            // 1. Screenshot + PickColor (verify lowercase XDG `version` property too)
            let shot_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.Screenshot",
            )
            .await
            .expect("screenshot proxy");
            let shot_ver: u32 = shot_proxy
                .get_property("version")
                .await
                .expect("lowercase version property");
            assert_eq!(shot_ver, 2);
            let mut s_opts = HashMap::new();
            s_opts.insert("interactive".to_string(), ov(true));
            let h_s1 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/s1").unwrap();
            let (code, res): (u32, HashMap<String, OwnedVariant>) = shot_proxy
                .call("Screenshot", &(h_s1, "org.test.Shot", "", s_opts))
                .await
                .expect("Screenshot call");
            assert_eq!(code, 0);
            let uri = String::try_from(res.get("uri").expect("uri").try_clone().unwrap()).unwrap();
            assert!(uri.starts_with("file:///"));
            assert!(uri.ends_with(".png"));

            let h_s2 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/s2").unwrap();
            let empty: HashMap<String, OwnedVariant> = HashMap::new();
            let (code, res): (u32, HashMap<String, OwnedVariant>) = shot_proxy
                .call("Screenshot", &(h_s2, "org.test.Cancel", "", empty.clone()))
                .await
                .expect("Screenshot cancel");
            assert_eq!(code, 1);
            assert!(res.is_empty());

            let h_c1 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/c1").unwrap();
            let (code, res): (u32, HashMap<String, OwnedVariant>) = shot_proxy
                .call("PickColor", &(h_c1, "org.test.Color", "", empty.clone()))
                .await
                .expect("PickColor call");
            assert_eq!(code, 0);
            let (r, g, b): (f64, f64, f64) =
                TryFrom::try_from(res.get("color").expect("color").try_clone().unwrap()).unwrap();
            assert!((r - 1.0).abs() < 1e-6);
            assert!((g - 128.0 / 255.0).abs() < 1e-6);
            assert!(b.abs() < 1e-6);

            // 2. AppChooser
            let app_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.AppChooser",
            )
            .await
            .expect("appchooser proxy");
            let h_a1 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/a1").unwrap();
            let (code, res): (u32, HashMap<String, OwnedVariant>) = app_proxy
                .call(
                    "ChooseApplication",
                    &(
                        h_a1,
                        "org.test.App",
                        "",
                        vec!["firefox".to_string(), "chromium".to_string()],
                        empty.clone(),
                    ),
                )
                .await
                .expect("ChooseApplication");
            assert_eq!(code, 0);
            let choice =
                String::try_from(res.get("choice").expect("choice").try_clone().unwrap()).unwrap();
            assert_eq!(choice, "firefox");

            // 3. Wallpaper (apply + cancel preview)
            let wall_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.Wallpaper",
            )
            .await
            .expect("wallpaper proxy");
            let wall_uri = format!("file://{}", sample_img.display());
            let mut w_opts = HashMap::new();
            w_opts.insert("set-on".to_string(), ov("both"));
            let h_w1 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/w1").unwrap();
            let code: u32 = wall_proxy
                .call(
                    "SetWallpaperURI",
                    &(h_w1, "org.test.Wall", "", wall_uri.clone(), w_opts),
                )
                .await
                .expect("SetWallpaperURI");
            assert_eq!(code, 0);
            let logged_wall = fs::read_to_string(&wallpaper_log).expect("read wall log");
            assert!(logged_wall.starts_with("both|"));

            let mut w_prev = HashMap::new();
            w_prev.insert("show-preview".to_string(), ov(true));
            let h_w2 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/w2").unwrap();
            let code: u32 = wall_proxy
                .call(
                    "SetWallpaperURI",
                    &(h_w2, "org.test.Wall", "", wall_uri, w_prev),
                )
                .await
                .expect("SetWallpaperURI preview cancel");
            assert_eq!(code, 1);

            // 4. Notification (v2 SupportedOptions + GLib GIcon (sv) decoding)
            let notif_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.Notification",
            )
            .await
            .expect("notif proxy");
            let notif_ver: u32 = notif_proxy
                .get_property("version")
                .await
                .expect("Notification lowercase version property");
            assert_eq!(notif_ver, 2);
            let supported_opts: HashMap<String, OwnedVariant> = notif_proxy
                .get_property("SupportedOptions")
                .await
                .expect("Notification.SupportedOptions property");
            assert!(supported_opts.is_empty());

            let mut n_map = HashMap::new();
            n_map.insert("title".to_string(), ov("Build Done"));
            n_map.insert("body".to_string(), ov("All checks passed"));
            n_map.insert("priority".to_string(), ov("urgent"));
            n_map.insert(
                "icon".to_string(),
                ov((
                    "themed".to_string(),
                    ov(vec!["dialog-information".to_string()]),
                )),
            );
            notif_proxy
                .call::<_, _, ()>("AddNotification", &("org.test.Notif", "n1", n_map))
                .await
                .expect("AddNotification");
            notif_proxy
                .call::<_, _, ()>("RemoveNotification", &("org.test.Notif", "n1"))
                .await
                .expect("RemoveNotification");
            let n_log = fs::read_to_string(&notif_log).expect("read notif log");
            assert!(n_log.contains("add|n1|urgent|Build Done|dialog-information"));
            assert!(n_log.contains("remove|n1|||"));

            // 5. Access
            let access_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.Access",
            )
            .await
            .expect("access proxy");
            let h_x1 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/x1").unwrap();
            let (code, _): (u32, HashMap<String, OwnedVariant>) = access_proxy
                .call(
                    "AccessDialog",
                    &(
                        h_x1,
                        "org.test.Access",
                        "",
                        "Allow Me",
                        "Sub",
                        "Body",
                        empty.clone(),
                    ),
                )
                .await
                .expect("AccessDialog grant");
            assert_eq!(code, 0);

            let h_x2 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/x2").unwrap();
            let (code, _): (u32, HashMap<String, OwnedVariant>) = access_proxy
                .call(
                    "AccessDialog",
                    &(
                        h_x2,
                        "org.test.Access",
                        "",
                        "Block Me",
                        "Sub",
                        "Body",
                        empty.clone(),
                    ),
                )
                .await
                .expect("AccessDialog deny");
            assert_eq!(code, 1);

            // 6. Settings (static + custom namespace + dynamic settings.sh override + NotFound)
            let settings_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.Settings",
            )
            .await
            .expect("settings proxy");
            let settings_ver: u32 = settings_proxy
                .get_property("version")
                .await
                .expect("Settings lowercase version property");
            assert_eq!(settings_ver, 2);
            let scheme_val: OwnedVariant = settings_proxy
                .call("ReadOne", &("org.freedesktop.appearance", "color-scheme"))
                .await
                .expect("ReadOne color-scheme");
            assert_eq!(u32::try_from(scheme_val).unwrap(), 1);

            // Dynamic settings.sh overrides contrast from 0 -> 1.
            let contrast_val: OwnedVariant = settings_proxy
                .call("Read", &("org.freedesktop.appearance", "contrast"))
                .await
                .expect("Read contrast");
            assert_eq!(u32::try_from(contrast_val).unwrap(), 1);

            let accent_val: OwnedVariant = settings_proxy
                .call("ReadOne", &("org.freedesktop.appearance", "accent-color"))
                .await
                .expect("ReadOne accent-color");
            let (ar, ag, ab): (f64, f64, f64) = TryFrom::try_from(accent_val).unwrap();
            assert!((ar - 0x89 as f64 / 255.0).abs() < 1e-6);
            assert!((ag - 0xb4 as f64 / 255.0).abs() < 1e-6);
            assert!((ab - 0xfa as f64 / 255.0).abs() < 1e-6);

            let all: HashMap<String, HashMap<String, OwnedVariant>> = settings_proxy
                .call("ReadAll", &(vec!["org.gnome.desktop.*".to_string()],))
                .await
                .expect("ReadAll gnome");
            let theme = String::try_from(
                all["org.gnome.desktop.interface"]["gtk-theme"]
                    .try_clone()
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(theme, "Adwaita-dark");
            let scale = f64::try_from(
                all["org.gnome.desktop.interface"]["text-scaling-factor"]
                    .try_clone()
                    .unwrap(),
            )
            .unwrap();
            assert!((scale - 1.25).abs() < 1e-9);

            let missing: Result<OwnedVariant, _> = settings_proxy
                .call("ReadOne", &("org.freedesktop.appearance", "nonexistent"))
                .await;
            assert!(missing.is_err());

            // 7. Inhibit + Request.Close + CreateMonitor + Session.Close
            let inhibit_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.Inhibit",
            )
            .await
            .expect("inhibit proxy");
            let h_i1 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/i1").unwrap();
            let mut i_opts = HashMap::new();
            i_opts.insert("reason".to_string(), ov("Playing video"));
            inhibit_proxy
                .call::<_, _, ()>("Inhibit", &(h_i1.clone(), "org.test.Player", "", 12u32, i_opts))
                .await
                .expect("Inhibit call");

            while !inhibit_started.exists() {
                tokio::task::yield_now().await;
            }
            assert_eq!(
                fs::read_to_string(&inhibit_started).expect("read marker"),
                "suspend,idle"
            );

            let req_proxy = Proxy::new(&conn, BUS_NAME, h_i1, REQUEST_IFACE)
                .await
                .expect("inhibit request proxy");
            req_proxy
                .call::<_, _, ()>("Close", &())
                .await
                .expect("Request.Close for Inhibit");

            let h_m1 =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/m1").unwrap();
            let sess = OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/session/2/s1")
                .unwrap();
            let code: u32 = inhibit_proxy
                .call(
                    "CreateMonitor",
                    &(h_m1, sess.clone(), "org.test.Player", ""),
                )
                .await
                .expect("CreateMonitor");
            assert_eq!(code, 0);

            inhibit_proxy
                .call::<_, _, ()>("QueryEndResponse", &(sess.clone(),))
                .await
                .expect("QueryEndResponse");

            let sess_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                sess,
                "org.freedesktop.impl.portal.Session",
            )
            .await
            .expect("session proxy");
            sess_proxy
                .call::<_, _, ()>("Close", &())
                .await
                .expect("Session.Close");

            // 8. Verify runtime-disabled filechooser interface is NOT exported
            let fc_proxy = Proxy::new(&conn, BUS_NAME, OBJECT_PATH, FILECHOOSER_IFACE)
                .await
                .expect("fc proxy");
            let h_fc =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/2/fc").unwrap();
            let disabled_res: Result<(u32, HashMap<String, OwnedVariant>), _> = fc_proxy
                .call("OpenFile", &(h_fc, "org.test.App", "", "Title", empty))
                .await;
            assert!(
                disabled_res.is_err(),
                "filechooser has enabled = false so OpenFile must fail"
            );
        });
    }

    #[test]
    fn dbus_replace_exits_cleanly_while_inhibit_is_active() {
        // Regression: daemon shutdown/NameLost previously did not cancel active Inhibit
        // subprocesses, causing Tokio's runtime drop to block waiting for `sleep` until timeout.
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");

        rt.block_on(async {
            let bus = PrivateBus::start();
            let home = tempfile::tempdir().expect("tempdir");
            let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
            fs::create_dir_all(&app_cfg).expect("mkdir cfg");

            let marker = home.path().join("inhibit_active");
            write_exec(
                &app_cfg.join("inhibit.sh"),
                &format!(
                    "#!/bin/sh\nset -eu\nprintf '%s' \"$$\" > '{m}.tmp'\nmv '{m}.tmp' '{m}'\nexec sleep 60\n",
                    m = marker.display(),
                ),
            );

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

            let inhibit_proxy = Proxy::new(
                &conn,
                BUS_NAME,
                OBJECT_PATH,
                "org.freedesktop.impl.portal.Inhibit",
            )
            .await
            .expect("inhibit proxy");
            let handle =
                OwnedObjectPath::try_from("/org/freedesktop/portal/desktop/request/7/i1").unwrap();
            let opts: HashMap<String, OwnedVariant> = HashMap::new();
            inhibit_proxy
                .call::<_, _, ()>("Inhibit", &(handle, "org.test.Holder", "", 8u32, opts))
                .await
                .expect("Inhibit call");

            while !marker.exists() {
                tokio::task::yield_now().await;
            }

            // Replace the running daemon; the first instance must cancel its active inhibit
            // subprocess and exit cleanly with code 0 without hanging on `sleep 60`.
            let _second =
                PortalGuard::spawn(home.path(), &bus.address, &["--no-config", "--replace"]);
            wait_for_owner_change(&mut changes, BUS_NAME).await;

            let status = first.0.wait().expect("wait for replaced daemon");
            assert!(
                status.success(),
                "replaced daemon with active inhibit should exit 0, got {status:?}"
            );

            // Verify the inhibitor subprocess itself was terminated (not orphaned).
            let pid = fs::read_to_string(&marker).expect("read inhibit pid");
            assert!(
                !Path::new(&format!("/proc/{}", pid.trim())).exists(),
                "inhibit subprocess pid {pid} should not remain alive after daemon exit"
            );
        });
    }
}

#[cfg(feature = "screencast")]
mod screencast_dbus {
    use std::collections::HashMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use zbus::{OwnedObjectPath, OwnedVariant, Proxy, Variant};

    use super::*;

    const SCREENCAST_IFACE: &str = "org.freedesktop.impl.portal.ScreenCast";
    const SESSION_IFACE: &str = "org.freedesktop.impl.portal.Session";
    const DESKTOP_PATH: &str = "/org/freedesktop/portal/desktop";

    type Results = HashMap<String, OwnedVariant>;

    fn ov<T: Into<Variant<'static>>>(v: T) -> OwnedVariant {
        v.into().try_into_owned().expect("owned variant")
    }

    fn path(p: &str) -> OwnedObjectPath {
        OwnedObjectPath::try_from(p).expect("object path")
    }

    /// A private bus, a portal reading `screencast.sh` from a scratch HOME, and a client.
    struct Harness {
        bus: PrivateBus,
        home: TempDir,
        conn: Connection,
        changes: NameOwnerChangedStream,
        portal: PortalGuard,
    }

    impl Harness {
        async fn start(script: &str) -> Self {
            let bus = PrivateBus::start();
            let home = tempfile::tempdir().expect("tempdir");
            let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
            fs::create_dir_all(&app_cfg).expect("mkdir cfg");
            let script_path = app_cfg.join("screencast.sh");
            fs::write(&script_path, script).expect("write script");
            fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).expect("chmod");

            let conn: Connection = Builder::address(bus.address.as_str())
                .build()
                .await
                .expect("client connect");
            let dbus = DBusProxy::new(&conn).await.expect("dbus proxy");
            let mut changes = dbus
                .receive_name_owner_changed()
                .await
                .expect("watch NameOwnerChanged");
            let portal = PortalGuard::spawn(home.path(), &bus.address, &["--no-config"]);
            wait_for_owner_change(&mut changes, BUS_NAME).await;
            Self {
                bus,
                home,
                conn,
                changes,
                portal,
            }
        }

        async fn screencast(&self) -> Proxy<'static> {
            Proxy::new(&self.conn, BUS_NAME, DESKTOP_PATH, SCREENCAST_IFACE)
                .await
                .expect("screencast proxy")
        }

        async fn session(&self, session: &str) -> Proxy<'static> {
            Proxy::new(&self.conn, BUS_NAME, session.to_owned(), SESSION_IFACE)
                .await
                .expect("session proxy")
        }

        /// CreateSession + SelectSources + Start; returns Start's response and results.
        async fn cast(&self, session: &str, select: Results) -> (u32, Results) {
            let sc = self.screencast().await;
            let (code, _): (u32, Results) = sc
                .call(
                    "CreateSession",
                    &(path("/r/1"), path(session), "org.test.App", Results::new()),
                )
                .await
                .expect("CreateSession");
            assert_eq!(code, 0);
            let (code, _): (u32, Results) = sc
                .call(
                    "SelectSources",
                    &(path("/r/2"), path(session), "org.test.App", select),
                )
                .await
                .expect("SelectSources");
            assert_eq!(code, 0);
            sc.call(
                "Start",
                &(
                    path("/r/3"),
                    path(session),
                    "org.test.App",
                    "",
                    Results::new(),
                ),
            )
            .await
            .expect("Start")
        }
    }

    fn streaming_script(home: &Path) -> String {
        format!(
            "#!/bin/sh\nset -eu\n\
             env | grep '^XDP_GIGAS_' > '{env}'\n\
             printf 'window toplevel abc\\n' > \"$XDP_GIGAS_OUT\"\n\
             echo $$ > '{pid}.tmp'\nmv '{pid}.tmp' '{pid}'\n\
             echo 77\nexec sleep 60\n",
            env = home.join("env").display(),
            pid = home.join("pid").display(),
        )
    }

    fn pid_alive(home: &Path) -> bool {
        let pid = fs::read_to_string(home.join("pid")).expect("pid file");
        Path::new(&format!("/proc/{}", pid.trim())).exists()
    }

    fn run(test: impl std::future::Future<Output = ()>) {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(test);
    }

    #[test]
    fn the_portal_offers_monitors_windows_and_both_cursor_modes() {
        run(async {
            let h = Harness::start("#!/bin/sh\n").await;
            let sc = h.screencast().await;
            let types: u32 = sc.get_property("AvailableSourceTypes").await.unwrap();
            let cursors: u32 = sc.get_property("AvailableCursorModes").await.unwrap();
            let version: u32 = sc.get_property("version").await.unwrap();
            assert_eq!((types, cursors, version), (3, 3, 5));
        });
    }

    #[test]
    fn start_gives_the_script_s_stream_and_restore_data_and_close_stops_it() {
        run(async {
            let home = tempfile::tempdir().expect("tempdir");
            let h = Harness::start(&streaming_script(home.path())).await;
            let mut select = Results::new();
            select.insert("types".into(), ov(3u32));
            select.insert("cursor_mode".into(), ov(2u32));
            select.insert("persist_mode".into(), ov(2u32));
            select.insert(
                "restore_data".into(),
                ov((
                    "xdg-desktop-portal-gigas".to_owned(),
                    1u32,
                    Variant::from("output DP-1".to_owned()),
                )),
            );
            let session = "/org/freedesktop/portal/desktop/session/1/s1";
            let (code, results) = h.cast(session, select).await;
            assert_eq!(code, 0, "{results:?}");

            let streams = format!("{:?}", results["streams"]);
            assert!(streams.contains("U32(77)"), "{streams}");
            assert!(
                streams.contains("\"source_type\"") && streams.contains("U32(2)"),
                "{streams}"
            );
            let restore = format!("{:?}", results["restore_data"]);
            assert!(restore.contains("toplevel abc"), "{restore}");
            assert_eq!(
                u32::try_from(results["persist_mode"].try_clone().unwrap()),
                Ok(2)
            );

            let env = fs::read_to_string(home.path().join("env")).expect("env");
            assert!(env.contains("XDP_GIGAS_RESTORE=output DP-1"), "{env}");
            assert!(env.contains("XDP_GIGAS_CURSOR=embedded"), "{env}");
            assert!(env.contains("XDP_GIGAS_TYPES=monitor,window"), "{env}");
            assert!(pid_alive(home.path()), "the script streams after Start");

            h.session(session)
                .await
                .call::<_, _, ()>("Close", &())
                .await
                .expect("Session.Close");
            while pid_alive(home.path()) {
                tokio::task::yield_now().await;
            }
        });
    }

    #[test]
    fn a_script_that_stops_streaming_closes_the_session() {
        run(async {
            let h = Harness::start(
                "#!/bin/sh\nprintf 'monitor output DP-1\\n' > \"$XDP_GIGAS_OUT\"\necho 5\n",
            )
            .await;
            let session = "/org/freedesktop/portal/desktop/session/1/s2";
            // Watch for Closed before Start: the script may end before Start returns.
            let session_proxy = h.session(session).await;
            let mut closed = session_proxy
                .receive_signal("Closed")
                .await
                .expect("watch Closed");
            let (code, results) = h.cast(session, Results::new()).await;
            assert_eq!(code, 0);
            assert!(
                !results.contains_key("restore_data"),
                "no persist_mode, no restore"
            );
            let next = poll_fn(|cx| Pin::new(&mut closed).poll_next(cx)).await;
            assert!(next.is_some(), "Session.Closed arrives");
            let gone = h
                .session(session)
                .await
                .call::<_, _, ()>("Close", &())
                .await;
            assert!(gone.is_err(), "the session object is removed");
        });
    }

    #[test]
    fn a_script_that_picks_nothing_cancels_and_a_failing_one_fails() {
        run(async {
            let h = Harness::start("#!/bin/sh\nexit 0\n").await;
            let (code, _) = h.cast("/s/cancel", Results::new()).await;
            assert_eq!(code, 1);
        });
        run(async {
            let h = Harness::start("#!/bin/sh\necho oops >&2\nexit 4\n").await;
            let (code, _) = h.cast("/s/fail", Results::new()).await;
            assert_eq!(code, 2);
        });
    }

    #[test]
    fn replacing_the_daemon_stops_a_running_screencast() {
        run(async {
            let home = tempfile::tempdir().expect("tempdir");
            let mut h = Harness::start(&streaming_script(home.path())).await;
            let mut select = Results::new();
            select.insert("types".into(), ov(2u32));
            let (code, _) = h.cast("/s/replace", select).await;
            assert_eq!(code, 0);
            assert!(pid_alive(home.path()));

            let _second =
                PortalGuard::spawn(h.home.path(), &h.bus.address, &["--no-config", "--replace"]);
            wait_for_owner_change(&mut h.changes, BUS_NAME).await;
            let status = h.portal.0.wait().expect("wait for the replaced daemon");
            assert!(status.success(), "{status:?}");
            assert!(!pid_alive(home.path()), "the screencast script is stopped");
        });
    }
}

/// Email, Account, Print and Background: a call, a script, a response.
#[cfg(any(
    feature = "email",
    feature = "account",
    feature = "print",
    feature = "background",
    feature = "lockdown",
    feature = "dynamiclauncher",
))]
mod script_portals {
    // Shared by the per-portal modules below; a build with only some portals leaves some
    // of these unused.
    #![allow(dead_code)]

    use std::collections::HashMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use zbus::{OwnedObjectPath, OwnedVariant, Proxy, Variant};

    use super::*;

    pub type Results = HashMap<String, OwnedVariant>;

    pub fn ov<T: Into<Variant<'static>>>(v: T) -> OwnedVariant {
        v.into().try_into_owned().expect("owned variant")
    }

    pub fn path(p: &str) -> OwnedObjectPath {
        OwnedObjectPath::try_from(p).expect("object path")
    }

    /// A private bus and a portal reading the given scripts from a scratch HOME.
    pub struct Harness {
        _bus: PrivateBus,
        pub home: TempDir,
        pub conn: Connection,
        _portal: PortalGuard,
    }

    impl Harness {
        pub async fn start(scripts: &[(&str, &str)]) -> Self {
            Self::start_with_config(scripts, None).await
        }

        /// Like [`Harness::start`], reading `config` as the portal's `config.toml`.
        pub async fn start_with_config(scripts: &[(&str, &str)], config: Option<&str>) -> Self {
            let bus = PrivateBus::start();
            let home = tempfile::tempdir().expect("tempdir");
            let app_cfg = home.path().join(".config/xdg-desktop-portal-gigas");
            fs::create_dir_all(&app_cfg).expect("mkdir cfg");
            for (name, body) in scripts {
                let script = app_cfg.join(name);
                fs::write(&script, body).expect("write script");
                fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");
            }
            let conn: Connection = Builder::address(bus.address.as_str())
                .build()
                .await
                .expect("client connect");
            let dbus = DBusProxy::new(&conn).await.expect("dbus proxy");
            let mut changes = dbus
                .receive_name_owner_changed()
                .await
                .expect("watch NameOwnerChanged");
            let args: &[&str] = match config {
                Some(text) => {
                    fs::write(app_cfg.join("config.toml"), text).expect("write config");
                    &[]
                }
                None => &["--no-config"],
            };
            let portal = PortalGuard::spawn(home.path(), &bus.address, args);
            wait_for_owner_change(&mut changes, BUS_NAME).await;
            Self {
                _bus: bus,
                home,
                conn,
                _portal: portal,
            }
        }

        pub async fn proxy(&self, iface: &'static str) -> Proxy<'static> {
            Proxy::new(
                &self.conn,
                BUS_NAME,
                "/org/freedesktop/portal/desktop",
                iface,
            )
            .await
            .expect("proxy")
        }

        /// A file in the scratch HOME, for scripts to write what they saw.
        pub fn file(&self, name: &str) -> std::path::PathBuf {
            self.home.path().join(name)
        }
    }

    pub fn run(test: impl std::future::Future<Output = ()>) {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(test);
    }

    #[cfg(feature = "email")]
    mod email {
        use super::*;

        const IFACE: &str = "org.freedesktop.impl.portal.Email";

        #[test]
        fn compose_email_hands_the_mail_to_the_script() {
            run(async {
                let seen = tempfile::tempdir().expect("tempdir");
                let log = seen.path().join("seen");
                let script = format!(
                    "#!/bin/sh\nset -eu\n{{ printf '%s|%s|%s\\n' \"$XDP_GIGAS_TO\" \"$XDP_GIGAS_SUBJECT\" \"$XDP_GIGAS_CC\"; \
                     cat \"$XDP_GIGAS_BODY_FILE\"; echo; cat \"$XDP_GIGAS_ATTACHMENTS_FILE\"; }} > '{}'\n",
                    log.display()
                );
                let h = Harness::start(&[("email.sh", &script)]).await;
                let mut options = Results::new();
                options.insert("address".into(), ov("a@x.org"));
                options.insert("cc".into(), ov(vec!["c@x.org"]));
                options.insert("subject".into(), ov("Report"));
                options.insert("body".into(), ov("line 1\nline 2"));
                options.insert("attachments".into(), ov(vec!["file:///tmp/r%201.pdf"]));
                let (code, _): (u32, Results) = h
                    .proxy(IFACE)
                    .await
                    .call(
                        "ComposeEmail",
                        &(path("/r/e1"), "org.test.Mail", "", options),
                    )
                    .await
                    .expect("ComposeEmail");
                assert_eq!(code, 0);
                assert_eq!(
                    fs::read_to_string(&log).expect("seen"),
                    "a@x.org|Report|c@x.org\nline 1\nline 2\n/tmp/r 1.pdf\n"
                );
            });
        }

        #[test]
        fn compose_email_is_cancelled_by_the_script_and_fails_on_a_remote_attachment() {
            run(async {
                let h = Harness::start(&[(
                    "email.sh",
                    "#!/bin/sh\necho cancel > \"$XDP_GIGAS_OUT\"\n",
                )])
                .await;
                let email = h.proxy(IFACE).await;
                let (code, _): (u32, Results) = email
                    .call("ComposeEmail", &(path("/r/e2"), "", "", Results::new()))
                    .await
                    .expect("ComposeEmail");
                assert_eq!(code, 1);
                let mut options = Results::new();
                options.insert("attachments".into(), ov(vec!["https://x.org/a"]));
                let (code, _): (u32, Results) = email
                    .call("ComposeEmail", &(path("/r/e3"), "", "", options))
                    .await
                    .expect("ComposeEmail");
                assert_eq!(code, 2);
            });
        }
    }

    #[cfg(feature = "account")]
    mod account {
        use super::*;

        const IFACE: &str = "org.freedesktop.impl.portal.Account";

        #[test]
        fn get_user_information_returns_what_the_script_shares() {
            run(async {
                let h = Harness::start(&[(
                    "account.sh",
                    "#!/bin/sh
printf 'id=u\nname=%s\nimage=/home/u/.face\n' \"$XDP_GIGAS_REASON\" > \"$XDP_GIGAS_OUT\"\n",
                )])
                .await;
                let mut options = Results::new();
                options.insert("reason".into(), ov("Sign recipes"));
                let (code, results): (u32, Results) = h
                    .proxy(IFACE)
                    .await
                    .call(
                        "GetUserInformation",
                        &(path("/r/a1"), "org.test.App", "", options),
                    )
                    .await
                    .expect("GetUserInformation");
                assert_eq!(code, 0);
                let text = |k: &str| String::try_from(results[k].try_clone().unwrap()).unwrap();
                assert_eq!(text("id"), "u");
                assert_eq!(text("name"), "Sign recipes");
                assert_eq!(text("image"), "file:///home/u/.face");
            });
        }

        #[test]
        fn a_script_that_shares_nothing_cancels() {
            run(async {
                let h = Harness::start(&[("account.sh", "#!/bin/sh\n")]).await;
                let (code, results): (u32, Results) = h
                    .proxy(IFACE)
                    .await
                    .call(
                        "GetUserInformation",
                        &(path("/r/a2"), "", "", Results::new()),
                    )
                    .await
                    .expect("GetUserInformation");
                assert_eq!((code, results.len()), (1, 0));
            });
        }
    }

    #[cfg(feature = "print")]
    mod print {
        use std::io::{Seek, Write};

        use zbus::Fd;

        use super::*;

        const IFACE: &str = "org.freedesktop.impl.portal.Print";

        #[test]
        fn prepare_then_print_with_the_token_prints_the_document_with_the_chosen_settings() {
            run(async {
                let seen = tempfile::tempdir().expect("tempdir");
                let log = seen.path().join("seen");
                let script = format!(
                    "#!/bin/sh\nset -eu\nif [ \"$XDP_GIGAS_MODE\" = prepare ]; then\n  \
                     cat \"$XDP_GIGAS_SETTINGS_FILE\" > \"$XDP_GIGAS_OUT\"\n  echo printer=Laser >> \"$XDP_GIGAS_OUT\"\nelse\n  \
                     {{ cat \"$XDP_GIGAS_SETTINGS_FILE\"; cat \"$XDP_GIGAS_FILE\"; }} > '{}'\nfi\n",
                    log.display()
                );
                let h = Harness::start(&[("print.sh", &script)]).await;
                let print = h.proxy(IFACE).await;
                let mut settings = Results::new();
                settings.insert("n-copies".into(), ov("2"));
                let mut page_setup = Results::new();
                page_setup.insert("Width".into(), ov(210.0f64));
                let (code, results): (u32, Results) = print
                    .call(
                        "PreparePrint",
                        &(
                            path("/r/p1"),
                            "org.test.App",
                            "",
                            "Doc",
                            settings,
                            page_setup,
                            Results::new(),
                        ),
                    )
                    .await
                    .expect("PreparePrint");
                assert_eq!(code, 0);
                let chosen = format!("{:?}", results["settings"]);
                assert!(
                    chosen.contains("Laser") && chosen.contains("n-copies"),
                    "{chosen}"
                );
                assert!(format!("{:?}", results["page-setup"]).contains("210"));
                let token = u32::try_from(results["token"].try_clone().unwrap()).unwrap();

                let mut document = tempfile::tempfile().expect("document");
                document
                    .write_all(b"%PDF-1.7 body")
                    .expect("write document");
                document.rewind().expect("rewind");
                let mut options = Results::new();
                options.insert("token".into(), ov(token));
                let (code, _): (u32, Results) = print
                    .call(
                        "Print",
                        &(
                            path("/r/p2"),
                            "org.test.App",
                            "",
                            "Doc",
                            Fd::from(&document),
                            options,
                        ),
                    )
                    .await
                    .expect("Print");
                assert_eq!(code, 0);
                assert_eq!(
                    fs::read_to_string(&log).expect("seen"),
                    "n-copies=2\nprinter=Laser\n%PDF-1.7 body"
                );
            });
        }

        #[test]
        fn an_empty_prepare_cancels() {
            run(async {
                let h = Harness::start(&[("print.sh", "#!/bin/sh\n")]).await;
                let (code, _): (u32, Results) = h
                    .proxy(IFACE)
                    .await
                    .call(
                        "PreparePrint",
                        &(
                            path("/r/p3"),
                            "",
                            "",
                            "",
                            Results::new(),
                            Results::new(),
                            Results::new(),
                        ),
                    )
                    .await
                    .expect("PreparePrint");
                assert_eq!(code, 1);
            });
        }
    }

    #[cfg(feature = "background")]
    mod background {
        use super::*;

        const IFACE: &str = "org.freedesktop.impl.portal.Background";

        const SCRIPT: &str = "#!/bin/sh\nset -eu\ncase \"$XDP_GIGAS_MODE\" in\n\
            app-state) printf 'firefox active\\norg.a background\\n' > \"$XDP_GIGAS_OUT\" ;;\n\
            notify) [ \"$XDP_GIGAS_APP_ID\" = org.a ] && echo forbid > \"$XDP_GIGAS_OUT\" ;;\n\
            autostart) cp \"$XDP_GIGAS_COMMANDLINE_FILE\" \"$HOME/autostart-$XDP_GIGAS_ENABLE\" ;;\n\
            esac\n";

        #[test]
        fn app_state_notify_and_autostart_go_through_the_script() {
            run(async {
                let h = Harness::start(&[("background.sh", SCRIPT)]).await;
                let background = h.proxy(IFACE).await;

                let states: Results = background
                    .call("GetAppState", &())
                    .await
                    .expect("GetAppState");
                assert_eq!(u32::try_from(states["firefox"].try_clone().unwrap()), Ok(2));
                assert_eq!(u32::try_from(states["org.a"].try_clone().unwrap()), Ok(0));

                let (code, results): (u32, Results) = background
                    .call("NotifyBackground", &(path("/r/b1"), "org.a", "A"))
                    .await
                    .expect("NotifyBackground");
                assert_eq!(code, 0);
                assert_eq!(u32::try_from(results["result"].try_clone().unwrap()), Ok(0));

                let enabled: bool = background
                    .call(
                        "EnableAutostart",
                        &("org.a", true, vec!["flatpak", "run", "org.a"], 0u32),
                    )
                    .await
                    .expect("EnableAutostart");
                assert!(enabled);
                assert_eq!(
                    fs::read_to_string(h.file("autostart-1")).expect("command line"),
                    "flatpak\nrun\norg.a\n"
                );
            });
        }
    }

    #[cfg(feature = "lockdown")]
    mod lockdown {
        use super::*;

        const IFACE: &str = "org.freedesktop.impl.portal.Lockdown";

        #[test]
        fn the_switches_come_from_the_config_and_writes_stay_in_memory() {
            run(async {
                let config = "[lockdown]\ndisable_camera = true\n";
                let h = Harness::start_with_config(&[], Some(config)).await;
                let lockdown = h.proxy(IFACE).await;
                let camera: bool = lockdown
                    .get_property("disable-camera")
                    .await
                    .expect("disable-camera");
                let printing: bool = lockdown
                    .get_property("disable-printing")
                    .await
                    .expect("disable-printing");
                assert!(camera);
                assert!(!printing);

                lockdown
                    .set_property("disable-printing", true)
                    .await
                    .expect("set disable-printing");
                // Uncached: ask the daemon itself, not the proxy's copy.
                let reply = h
                    .conn
                    .call_method(
                        Some(BUS_NAME),
                        "/org/freedesktop/portal/desktop",
                        Some("org.freedesktop.DBus.Properties"),
                        "Get",
                        &(IFACE, "disable-printing"),
                    )
                    .await
                    .expect("Properties.Get");
                let value: OwnedVariant = reply.body().deserialize().expect("variant");
                let printing = bool::try_from(value).expect("bool");
                assert!(printing);
                assert_eq!(
                    fs::read_to_string(h.file(".config/xdg-desktop-portal-gigas/config.toml"))
                        .expect("config"),
                    config
                );
            });
        }
    }

    #[cfg(feature = "dynamiclauncher")]
    mod dynamiclauncher {
        use super::*;

        const IFACE: &str = "org.freedesktop.impl.portal.DynamicLauncher";

        /// Names a launcher after its type and the icon's size; cancels the app `org.no`;
        /// gives a token to `org.trusted` only.
        const SCRIPT: &str = "#!/bin/sh\nset -eu\ncase \"$XDP_GIGAS_MODE\" in\n\
            prepare) [ \"$XDP_GIGAS_APP_ID\" = org.no ] && exit 0\n\
              printf '%s %s %s\\n' \"$XDP_GIGAS_NAME\" \"$XDP_GIGAS_LAUNCHER_TYPE\" \"$(wc -c < \"$XDP_GIGAS_ICON_FILE\")\" > \"$XDP_GIGAS_OUT\" ;;\n\
            token) [ \"$XDP_GIGAS_APP_ID\" = org.trusted ] && echo allow > \"$XDP_GIGAS_OUT\" || true ;;\n\
            esac\n";

        fn icon() -> OwnedVariant {
            ov(Variant::from(("bytes", Variant::from(vec![7u8; 5]))))
        }

        #[test]
        fn prepare_install_names_the_launcher_and_keeps_the_icon() {
            run(async {
                let h = Harness::start(&[("dynamiclauncher.sh", SCRIPT)]).await;
                let launcher = h.proxy(IFACE).await;
                let types: u32 = launcher
                    .get_property("SupportedLauncherTypes")
                    .await
                    .expect("SupportedLauncherTypes");
                assert_eq!(types, 3);

                let mut options = Results::new();
                options.insert("launcher_type".into(), ov(2u32));
                options.insert("target".into(), ov("https://mail.example.org"));
                let (code, results): (u32, Results) = launcher
                    .call(
                        "PrepareInstall",
                        &(path("/r/d1"), "org.web", "", "Mail", icon(), options),
                    )
                    .await
                    .expect("PrepareInstall");
                assert_eq!(code, 0);
                assert_eq!(
                    String::try_from(results["name"].try_clone().unwrap()).unwrap(),
                    "Mail webapp 5"
                );
                // Regression: the frontend rejects an `icon` that isn't a variant holding
                // the serialized icon ("Expected type 'v' for option 'icon', got '(sv)'").
                assert_eq!(
                    *results["icon"],
                    Variant::Variant(Box::new(Variant::from(icon()))),
                    "icon comes back as a variant holding the serialized icon"
                );

                let (code, _): (u32, Results) = launcher
                    .call(
                        "PrepareInstall",
                        &(path("/r/d2"), "org.no", "", "Mail", icon(), Results::new()),
                    )
                    .await
                    .expect("PrepareInstall");
                assert_eq!(code, 1, "an empty answer cancels");
            });
        }

        #[test]
        fn only_the_apps_the_script_allows_get_a_token() {
            run(async {
                let h = Harness::start(&[("dynamiclauncher.sh", SCRIPT)]).await;
                let launcher = h.proxy(IFACE).await;
                let trusted: u32 = launcher
                    .call("RequestInstallToken", &("org.trusted", Results::new()))
                    .await
                    .expect("RequestInstallToken");
                let other: u32 = launcher
                    .call("RequestInstallToken", &("org.other", Results::new()))
                    .await
                    .expect("RequestInstallToken");
                assert_eq!((trusted, other), (0, 2));
            });
        }
    }
}
