#![cfg(unix)]

use flate2::write::GzEncoder;
use flate2::Compression;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_root(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64,Ordering};
    static NEXT:AtomicU64=AtomicU64::new(0);
    loop{
        let dir=std::env::temp_dir().join(format!("wang-update-{name}-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        match fs::create_dir(&dir){
            Ok(())=>return dir.canonicalize().unwrap(),
            Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,
            Err(e)=>panic!("fixture temporary directory: {e}"),
        }
    }
}

fn host_target() -> &'static str {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-musl"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "aarch64-unknown-linux-musl"
    } else {
        "unsupported"
    }
}

#[test]
fn unix_installer_detects_hardware_before_network_or_activation() {
    let root = temp_root("detect");
    let script = include_str!("../../../scripts/install.sh");
    let fixture = format!(
        r#"uname() {{ if [ "$1" = -s ]; then echo "$OS_NAME"; else echo "$ARCH_NAME"; fi; }}
sysctl() {{ case "$2" in sysctl.proc_translated) echo "$TRANSLATED";; hw.optional.arm64) echo "$ARM";; esac; }}
curl() {{ echo invoked >&2; echo '{{}}'; }}
{script}"#
    );
    let check = |os: &str, arch: &str, translated: &str, arm: &str, args: &[&str]| {
        let output = Command::new("/bin/sh")
            .args(["-c", &fixture, "install.sh"])
            .args(args)
            .env("OS_NAME", os)
            .env("ARCH_NAME", arch)
            .env("TRANSLATED", translated)
            .env("ARM", arm)
            .env("HOME", &root)
            .env("WANG_PREFIX", root.join("install"))
            .env_remove("GITHUB_TOKEN")
            .output()
            .unwrap();
        assert!(!output.status.success());
        text(&output.stderr)
    };
    for command in ["--version", "--use", "--rollback"] {
        for value in ["0", ""] {
            let err = check("Darwin", "x86_64", value, value, &[command, "v1.2.3"]);
            assert!(err.contains("Apple Silicon") && !err.contains("invoked"), "{err}");
        }
    }
    for (os, arch, translated, arm, target) in [
        ("Darwin", "arm64", "", "", "aarch64-apple-darwin"),
        ("Darwin", "x86_64", "1", "0", "aarch64-apple-darwin"),
        ("Darwin", "x86_64", "", "1", "aarch64-apple-darwin"),
        ("Linux", "x86_64", "", "", "x86_64-unknown-linux-musl"),
        ("Linux", "aarch64", "", "", "aarch64-unknown-linux-musl"),
    ] {
        let err = check(os, arch, translated, arm, &["--version", "v1.2.3"]);
        assert!(err.contains(&format!("wang-1.2.3-{target}.tar.gz")), "{err}");
    }
    assert!(!root.join("install").exists());
    // The x64 translation layer can populate HOME/.cache/rosetta while
    // running /bin/sh. Still reject any installer files or links in HOME.
    for entry in fs::read_dir(&root).unwrap() {
        let entry = entry.unwrap();
        assert_eq!(entry.file_name(), ".cache");
        assert!(entry.file_type().unwrap().is_dir());
        for cache in fs::read_dir(entry.path()).unwrap() {
            assert_eq!(cache.unwrap().file_name(), "rosetta");
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unix_offline_activation_preserves_minimal_path_without_download_tools() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let root = temp_root("offline-path");
    let bin = root.join("bin");
    fs::create_dir(&bin).unwrap();
    for name in ["sed", "readlink", "basename", "mkdir", "ln", "dirname", "mktemp", "mv", "rm", "rmdir"] {
        let source = ["/bin", "/usr/bin"].map(|p| Path::new(p).join(name))
            .into_iter().find(|p| p.is_file()).unwrap();
        symlink(source, bin.join(name)).unwrap();
    }
    let prefix = root.join("prefix");
    let version = prefix.join("versions/v1.2.3");
    fs::create_dir_all(&version).unwrap();
    let exe = version.join("wang");
    fs::write(&exe, "#!/bin/sh\n[ \"$PATH\" = \"$HOME/bin\" ] || exit 1\necho wang 1.2.3\n").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    for action in ["--use", "--rollback", "--list"] {
        let mut command = Command::new("/bin/sh");
        command.arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/install.sh"))
            .arg(action)
            .env("PATH", &bin).env("HOME", &root).env("WANG_PREFIX", &prefix);
        if action != "--list" {
            command.arg("1.2.3");
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{action}: {output:?}");
        assert_eq!(current_target(&prefix), "v1.2.3");
    }
    for requested in ["1.2.3/../v1.2.3", "../elsewhere", "1.2.3\n"] {
        let output = Command::new("/bin/sh")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/install.sh"))
            .args(["--use", requested])
            .env("PATH", &bin).env("HOME", &root).env("WANG_PREFIX", &prefix)
            .output().unwrap();
        assert!(!output.status.success(), "unexpected activation of {requested:?}");
        assert_eq!(fs::read_link(prefix.join("current")).unwrap(), version);
    }
    fs::remove_dir_all(root).unwrap();
}

fn tar_header(name: &str, size: usize) -> [u8; 512] {
    let mut header = [0u8; 512];
    header[..name.len()].copy_from_slice(name.as_bytes());
    header[100..108].copy_from_slice(b"0000755\0");
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    let size_octal = format!("{size:011o}\0");
    header[124..136].copy_from_slice(size_octal.as_bytes());
    header[136..148].copy_from_slice(b"00000000000\0");
    header[148..156].copy_from_slice(b"        ");
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let sum: u32 = header.iter().map(|b| *b as u32).sum();
    let checksum = format!("{sum:06o}\0 ");
    header[148..156].copy_from_slice(checksum.as_bytes());
    header
}

fn host_lib_name() -> &'static str {
    if cfg!(target_os = "macos") { "libwang_host.dylib" } else { "libwang_host.so" }
}

fn release_tar_gz(wang: &[u8], host_lib: &[u8]) -> Vec<u8> {
    let mut tar = Vec::new();
    for (name, data) in [( "wang", wang ), (host_lib_name(), host_lib)] {
        tar.extend_from_slice(&tar_header(name, data.len()));
        tar.extend_from_slice(data);
        let pad = (512 - data.len() % 512) % 512;
        tar.extend(std::iter::repeat(0u8).take(pad));
    }
    tar.extend(std::iter::repeat(0u8).take(1024));
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&tar).unwrap();
    encoder.finish().unwrap()
}

fn write_release(root: &Path, version: &str, wang: &[u8], host_lib: &[u8]) -> String {
    let version = version.trim_start_matches('v');
    let dir = root.join(format!("v{version}"));
    fs::create_dir_all(&dir).unwrap();
    let asset_name = format!("wang-{version}-{}.tar.gz", host_target());
    let archive = release_tar_gz(wang, host_lib);
    fs::write(dir.join(&asset_name), &archive).unwrap();
    let digest = Sha256::digest(&archive)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    fs::write(dir.join("SHA256SUMS"), format!("{digest}  {asset_name}\n")).unwrap();
    asset_name
}

fn make_install(root: &Path, version: &str, content: &str) {
    let dir = root.join("versions").join(format!("v{version}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("wang"), content).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir.join("wang"),fs::Permissions::from_mode(0o755)).unwrap();
    let current = root.join("current");
    let _ = fs::remove_file(&current);
    std::os::unix::fs::symlink(&dir, current).unwrap();
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn current_target(root: &Path) -> String {
    fs::read_link(root.join("current"))
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

#[test]
fn unix_installer_requires_matching_release_and_verified_archive_before_activation() {
    if host_target() == "unsupported" { return; }
    const INSTALL: &str = include_str!("../../../scripts/install.sh");
    assert_eq!(INSTALL, include_str!("../../../site/install.sh"));
    // A shell function intercepts every request, including mirror retries.
    // Files and launchers are confined to a unique temporary HOME.
    let script = [r#"curl() (
    dest=
    auth=no
    while [ "$#" -gt 0 ]; do
        case "$1" in
            -o) dest=$2; shift ;;
            Authorization:*) auth=yes ;;
            https://*) endpoint=$1 ;;
        esac
        shift
    done
    echo "$endpoint" >> "$HOME/requests"
    if [ "$auth" = yes ]; then
        case "$endpoint" in https://api.github.com/*) ;; *) exit 23 ;; esac
    fi
    case "$endpoint" in
        https://api.github.com/*)
            case "$MODE" in api-rate-limit) echo 403; exit 0 ;; api-*|redirect-*) exit 22 ;; esac
            printf '%s\n' "$METADATA" > "$dest"
            echo 200 ;;
        https://github.com/neko233-com/wang-lang/releases/latest)
            case "$MODE" in
                redirect-foreign) echo '302 https://example.org/releases/tag/v1.2.3' ;;
                redirect-unsafe) echo '302 https://github.com/neko233-com/wang-lang/releases/tag/v1.2.3/../v9' ;;
                redirect-unstable) echo '302 https://github.com/neko233-com/wang-lang/releases/tag/v1.2.3-rc.1' ;;
                redirect-ok) echo '302 https://github.com/neko233-com/wang-lang/releases/tag/v1.2.3' ;;
                *) exit 22 ;;
            esac ;;
        */SHA256SUMS)
            printf '%s' "$MANIFEST" > "$dest"
            case "$MODE" in failed) exit 22 ;; bad-sums-http) echo 403 ;; *) echo 200 ;; esac ;;
        */"$PACKAGE")
            if [ "$MODE" = fallback ]; then
                case "$endpoint" in https://github.com/*) exit 22 ;; esac
            fi
            cp "$HOME/archive" "$dest"
            if [ "$MODE" = bad-package-http ]; then echo 404; else echo 200; fi ;;
        *) exit 22 ;;
    esac
)
"#, INSTALL].concat();
    let archive = release_tar_gz(b"#!/bin/sh\necho wang 1.2.3\n", b"host");
    let hash = format!("{:x}", Sha256::digest(&archive));
    let asset = format!("wang-1.2.3-{}.tar.gz", host_target());
    let base = "https://github.com/neko233-com/wang-lang/releases/download/v1.2.3";
    let check = format!("{hash}  {asset}\n");
    let mut failures = Vec::new();
    for mode in ["missing", "failed", "empty", "unlisted", "malformed", "conflict", "mismatch",
        "wrong-tag", "wrong-package", "wrong-sums", "unsafe-tag", "pinned", "latest", "mirror", "fallback",
        "api-down", "api-rate-limit", "api-missing-sum", "api-conflict", "redirect-ok", "redirect-foreign", "redirect-unsafe",
        "redirect-unstable", "latest-invalid", "bad-sums-http", "bad-package-http"] {
        let root = temp_root(&format!("unix-installer-{mode}"));
        let prefix = root.join("installed tools");
        make_install(&prefix, "1.0.0", "untouched");
        fs::write(root.join("archive"), &archive).unwrap();
        let mut metadata = serde_json::json!({
            "tag_name": "v1.2.3",
            "assets": [
                {"name": asset, "browser_download_url": format!("{base}/{asset}")},
                {"name": "SHA256SUMS", "browser_download_url": format!("{base}/SHA256SUMS")}
            ]
        });
        let manifest = match mode {
            "missing" => { metadata["assets"].as_array_mut().unwrap().pop(); check.clone() }
            "empty" | "api-missing-sum" => String::new(),
            "unlisted" => check.replace(".tar.gz", "XtarXgz"),
            "malformed" => format!("{check}bad  {asset}\n"),
            "conflict" | "api-conflict" => format!("{check}{}  {asset}\n", "a".repeat(64)),
            "mismatch" => format!("{}  {asset}\n", "a".repeat(64)),
            "wrong-tag" => { metadata["tag_name"] = "v1.2.4".into(); check.clone() }
            "latest-invalid" => { metadata["tag_name"] = "v1.2.3/../v9".into(); check.clone() }
            "wrong-package" => {
                metadata["assets"][0]["browser_download_url"] = format!("https://example.org/{asset}").into();
                check.clone()
            }
            "wrong-sums" => {
                metadata["assets"][1]["browser_download_url"] = format!("{base}/other/SHA256SUMS").into();
                check.clone()
            }
            "latest" => format!("{}  {asset}\r\n", hash.to_ascii_uppercase()),
            "fallback" => format!("{check}{hash} *{asset}\n"),
            _ => check.clone(),
        };
        let version = match mode {
            "unsafe-tag" => "1.2.3/../v9",
            "latest" | "latest-invalid" => "latest",
            _ if mode.starts_with("redirect-") => "latest",
            _ => "1.2.3",
        };
        let mirror = match mode { "mirror" => "ghproxy", "fallback" => "auto", _ => "github" };
        let output = Command::new("/bin/sh")
            .args(["-c", &script, "install.sh", "--version", version, "--mirror", mirror])
            .env("MODE", mode).env("MANIFEST", manifest).env("METADATA", metadata.to_string())
            .env("PACKAGE", &asset).env("HOME", &root).env("WANG_PREFIX", &prefix)
            .env("TMPDIR", &root).env("GITHUB_TOKEN", if mode == "mirror" { "fixture" } else { "" })
            .output().unwrap();
        let requests = fs::read_to_string(root.join("requests")).unwrap_or_default();
        let installed = matches!(mode, "pinned" | "latest" | "mirror" | "fallback" | "api-down" | "api-rate-limit" | "redirect-ok");
        if output.status.success() != installed
            || current_target(&prefix) != if installed { "v1.2.3" } else { "v1.0.0" }
            || prefix.join("versions/v1.2.3").exists() != installed
            || (mode == "unsafe-tag" && !requests.is_empty())
            || (!installed && !matches!(mode, "mismatch" | "bad-package-http") && requests.contains(&asset))
            || (requests.lines().any(|url| url == "https://github.com/neko233-com/wang-lang/releases/latest")
                != mode.starts_with("redirect-"))
        {
            failures.push(format!("{mode}: {}", text(&output.stderr)));
        }
        if installed && output.status.success() {
            let proxy = match mode {
                "mirror" => "https://gh-proxy.com/",
                "fallback" => "https://ghfast.top/",
                _ => "",
            };
            let urls = requests.lines().collect::<Vec<_>>();
            let api = if version == "latest" { "latest" } else { "tags/v1.2.3" };
            if !urls.contains(&format!("https://api.github.com/repos/neko233-com/wang-lang/releases/{api}").as_str())
                || !urls.contains(&format!("{proxy}{base}/{asset}").as_str())
                || !urls.contains(&format!("{base}/SHA256SUMS").as_str())
                || urls.iter().filter(|url| url.ends_with("/SHA256SUMS")).count() != 1
            {
                failures.push(format!("{mode}: unexpected endpoints {requests}"));
            }
        }
        assert_eq!(fs::read(prefix.join("versions/v1.0.0/wang")).unwrap(), b"untouched");
        fs::remove_dir_all(root).unwrap();
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn update_installs_verified_source_release_and_switches_atomically() {
    let root = temp_root("install");
    let prefix = root.join("prefix");
    let source = root.join("source");
    make_install(&prefix, "1.0.0", "old");
    let version = "1.2.0";
    let asset = write_release(&source, version, b"new-binary", b"new-host");
    fs::write(source.join("latest"), "v1.2.0\n").unwrap();
    let output = run(&[
        "update",
        "--prefix",
        prefix.to_str().unwrap(),
        "--source-dir",
        source.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("updated to v1.2.0"));
    assert_eq!(fs::read(prefix.join("versions/v1.2.0/wang")).unwrap(), b"new-binary");
    assert_eq!(fs::read(prefix.join(format!("versions/v1.2.0/{}", host_lib_name()))).unwrap(), b"new-host");
    assert_eq!(current_target(&prefix), "v1.2.0");
    assert_eq!(fs::read(prefix.join("current/wang")).unwrap(), b"new-binary");

    // Listing marks the active version.
    let list = run(&["update", "--prefix", prefix.to_str().unwrap(), "--list"]);
    assert!(list.status.success(), "{}", text(&list.stderr));
    let list_text = text(&list.stdout);
    assert!(list_text.contains("* v1.2.0"), "{list_text}");
    assert!(list_text.contains("  v1.0.0"), "{list_text}");

    // Explicit local rollback needs no release source; --version is a verified release request.
    let switch = run(&[
        "update",
        "--prefix",
        prefix.to_str().unwrap(),
        "--rollback",
        "v1.0.0",
    ]);
    assert!(switch.status.success(), "{}", text(&switch.stderr));
    assert_eq!(current_target(&prefix), "v1.0.0");
    let _ = fs::remove_dir_all(&root);
    let _ = asset;
}

#[test]
fn update_rejects_bad_checksum_and_preserves_current() {
    let root = temp_root("checksum");
    let prefix = root.join("prefix");
    let source = root.join("source");
    make_install(&prefix, "1.0.0", "old");
    write_release(&source, "1.2.0", b"good", b"host");
    fs::write(source.join("latest"), "v1.2.0\n").unwrap();
    let dir = source.join("v1.3.0");
    fs::create_dir_all(&dir).unwrap();
    let asset_name = format!("wang-1.3.0-{}.tar.gz", host_target());
    fs::write(dir.join(&asset_name), release_tar_gz(b"bad", b"host")).unwrap();
    fs::write(
        dir.join("SHA256SUMS"),
        format!("{}  {asset_name}\n", "0".repeat(64)),
    )
    .unwrap();
    fs::write(source.join("latest"), "v1.3.0\n").unwrap();
    let output = run(&[
        "update",
        "--prefix",
        prefix.to_str().unwrap(),
        "--source-dir",
        source.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("SHA256 mismatch"), "{}", text(&output.stderr));
    assert_eq!(current_target(&prefix), "v1.0.0");
    assert!(!prefix.join("versions/v1.3.0").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rollback_switches_versions_and_rejects_unknown_or_unsafe_links() {
    let root = temp_root("rollback");
    let prefix = root.join("prefix");
    let versions = prefix.join("versions");
    for (version, content) in [("0.9.0", "old"), ("1.0.0", "current"), ("1.2.0", "new")] {
        let dir = versions.join(format!("v{version}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("wang"), content).unwrap();
    }
    let current = prefix.join("current");
    std::os::unix::fs::symlink(versions.join("v1.0.0"), &current).unwrap();

    let target = run(&[
        "update",
        "--prefix",
        prefix.to_str().unwrap(),
        "--rollback",
        "v0.9.0",
    ]);
    assert!(target.status.success(), "{}", text(&target.stderr));
    assert_eq!(current_target(&prefix), "v0.9.0");

    let previous = run(&["update", "--prefix", prefix.to_str().unwrap(), "--rollback"]);
    assert!(previous.status.success(), "{}", text(&previous.stderr));
    assert_eq!(current_target(&prefix), "v1.2.0");

    let missing = run(&[
        "update",
        "--prefix",
        prefix.to_str().unwrap(),
        "--rollback",
        "v9.9.9",
    ]);
    assert!(!missing.status.success());
    assert!(text(&missing.stderr).contains("not installed"));
    assert_eq!(current_target(&prefix), "v1.2.0");

    let bad_version = run(&[
        "update",
        "--prefix",
        prefix.to_str().unwrap(),
        "--rollback",
        "../escape",
    ]);
    assert!(!bad_version.status.success());
    assert!(text(&bad_version.stderr).contains("invalid Wang version"));

    // Refuse replacing a real directory that is not a managed current link.
    fs::remove_file(&current).unwrap();
    fs::create_dir_all(&current).unwrap();
    fs::write(current.join("keep.txt"), "keep").unwrap();
    let refused = run(&[
        "update",
        "--prefix",
        prefix.to_str().unwrap(),
        "--rollback",
        "v1.0.0",
    ]);
    assert!(!refused.status.success());
    assert!(text(&refused.stderr).contains("refusing to replace non-symlink"));
    assert!(current.join("keep.txt").is_file());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn verified_update_refuses_same_tag_drift_foreign_links_and_locked_prefix() {
    let root=temp_root("immutable");let prefix=root.join("prefix");let source=root.join("source");
    make_install(&prefix,"1.0.0","old");
    write_release(&source,"1.2.0",b"new-binary",b"new-host");
    fs::write(source.join("latest"),"v1.2.0").unwrap();
    let update=||run(&["update","--prefix",prefix.to_str().unwrap(),"--source-dir",source.to_str().unwrap()]);
    assert!(update().status.success());
    assert!(update().status.success());
    let current=prefix.join("current");let candidate=prefix.join("versions/v1.2.0");
    assert!(candidate.join(".wang-release-receipt").is_file());
    fs::write(candidate.join("wang"),b"tampered").unwrap();
    let result=update();assert!(!result.status.success());
    assert_eq!(fs::read(candidate.join("wang")).unwrap(),b"tampered");
    assert_eq!(current_target(&prefix),"v1.2.0");
    let rollback=|version|run(&["update","--prefix",prefix.to_str().unwrap(),"--rollback",version]);
    assert!(rollback("v1.0.0").status.success());
    assert!(!rollback("v1.2.0").status.success());
    assert_eq!(current_target(&prefix),"v1.0.0");
    fs::write(candidate.join("wang"),b"new-binary").unwrap();
    assert!(rollback("v1.2.0").status.success());
    let extra=candidate.join("foreign.dll");fs::write(&extra,b"foreign").unwrap();
    assert!(rollback("v1.0.0").status.success());
    assert!(!update().status.success());
    assert!(!rollback("v1.2.0").status.success());
    assert_eq!(current_target(&prefix),"v1.0.0");
    assert_eq!(fs::read(&extra).unwrap(),b"foreign");fs::remove_file(extra).unwrap();
    assert!(rollback("v1.2.0").status.success());
    let lock=prefix.join(".wang-install.lock");fs::create_dir(&lock).unwrap();
    assert!(!update().status.success());assert!(lock.is_dir());fs::remove_dir(&lock).unwrap();
    let foreign=root.join("foreign");fs::create_dir(&foreign).unwrap();fs::write(foreign.join("wang"),b"foreign").unwrap();
    fs::remove_file(&current).unwrap();std::os::unix::fs::symlink(&foreign,&current).unwrap();
    assert!(!update().status.success());assert_eq!(fs::read_link(&current).unwrap(),foreign);
    assert_eq!(fs::read(foreign.join("wang")).unwrap(),b"foreign");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn verified_update_refuses_duplicate_links_truncated_and_unbounded_tar_members() {
    let root=temp_root("archive-shape");let prefix=root.join("prefix");let source=root.join("source");
    make_install(&prefix,"1.0.0","old");
    let version="1.2.0";let release=source.join("v1.2.0");fs::create_dir_all(&release).unwrap();
    let name=format!("wang-{version}-{}.tar.gz",host_target());
    let mutate_header=|name:&str,size:usize,kind:u8|{
        let mut h=tar_header(name,size);h[156]=kind;h[148..156].fill(b' ');
        let sum:u32=h.iter().map(|x|u32::from(*x)).sum();h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());h
    };
    let mut valid=Vec::new();valid.extend(tar_header("wang",1));valid.extend([1]);valid.extend([0;511]);
    let mut duplicate=valid.clone();duplicate.extend(valid.clone());duplicate.extend([0;1024]);
    let mut symlink=Vec::new();symlink.extend(mutate_header("wang",0,b'2'));symlink.extend([0;1024]);
    let mut unsafe_name=Vec::new();unsafe_name.extend(tar_header("../wang",1));unsafe_name.extend([1]);unsafe_name.extend([0;1535]);
    let mut too_large=Vec::new();too_large.extend(tar_header("wang",268_435_457));too_large.extend([0;1024]);
    let mut truncated=Vec::new();truncated.extend(tar_header("wang",3));truncated.extend([1]);
    for bytes in [duplicate,symlink,unsafe_name,too_large,truncated]{
        let mut encoder=GzEncoder::new(Vec::new(),Compression::default());encoder.write_all(&bytes).unwrap();
        let archive=encoder.finish().unwrap();
        fs::write(release.join(&name),&archive).unwrap();
        fs::write(release.join("SHA256SUMS"),format!("{:x}  {name}\n",Sha256::digest(&archive))).unwrap();
        let result=run(&["update","--version",version,"--prefix",prefix.to_str().unwrap(),"--source-dir",source.to_str().unwrap()]);
        assert!(!result.status.success(),"{}",text(&result.stdout));
        assert_eq!(current_target(&prefix),"v1.0.0");assert!(!prefix.join("versions/v1.2.0").exists());
        assert!(!prefix.join(".wang-install.lock").exists());
        assert!(!fs::read_dir(prefix.join("versions")).unwrap().any(|e|e.unwrap().file_name().to_string_lossy().starts_with(".wang-")));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unix_installer_receipt_rollback_refuses_tampered_and_unknown_files() {
    use std::os::unix::fs::PermissionsExt;
    if host_target()=="unsupported"{return;}
    let root=temp_root("receipt-rollback");let prefix=root.join("prefix");
    make_install(&prefix,"1.0.0","#!/bin/sh\necho wang 1.0.0\n");
    let candidate=prefix.join("versions/v1.2.0");fs::create_dir(&candidate).unwrap();
    let exe=candidate.join("wang");let bytes=b"#!/bin/sh\necho wang 1.2.0\n";
    fs::write(&exe,bytes).unwrap();fs::set_permissions(&exe,fs::Permissions::from_mode(0o755)).unwrap();
    let digest=format!("{:x}",Sha256::digest(bytes));
    fs::write(candidate.join(".wang-release-receipt"),format!("wang-release/1\ntag=v1.2.0\ntarget={}\narchive-sha256={}\nwang={digest}\n{}=absent\n",host_target(),"a".repeat(64),host_lib_name())).unwrap();
    let install=|version:&str|Command::new("/bin/sh").arg(concat!(env!("CARGO_MANIFEST_DIR"),"/../../scripts/install.sh"))
        .args(["--rollback",version]).env("HOME",&root).env("WANG_PREFIX",&prefix).env("CWANG","0").output().unwrap();
    assert!(install("v1.2.0").status.success());assert_eq!(current_target(&prefix),"v1.2.0");
    assert!(install("v1.0.0").status.success());
    fs::write(&exe,b"#!/bin/sh\necho wang 1.2.0\n# drift\n").unwrap();
    assert!(!install("v1.2.0").status.success());assert_eq!(current_target(&prefix),"v1.0.0");
    fs::write(&exe,bytes).unwrap();
    let extra=candidate.join("foreign.dylib");fs::write(&extra,b"foreign").unwrap();
    assert!(!install("v1.2.0").status.success());assert_eq!(current_target(&prefix),"v1.0.0");
    assert_eq!(fs::read(&extra).unwrap(),b"foreign");fs::remove_file(extra).unwrap();
    assert!(install("v1.2.0").status.success());assert_eq!(current_target(&prefix),"v1.2.0");
    fs::remove_dir_all(root).unwrap();
}
