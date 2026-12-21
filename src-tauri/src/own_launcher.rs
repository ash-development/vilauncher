//! A project's own launcher: the app some projects ship beside their game program (Vesper's
//! `VesperLauncher.exe`, XSEmu's `XSEmuLauncher`) for what VILauncher does not offer, such as
//! the project's performance overlay, a cutscene skip or more graphics settings. It is found
//! in the installed files, or else in the project's latest GitHub release, and is fetched only
//! when the player asks to open it.

use crate::release::{self, Asset};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The record of a launcher fetched from a release, in the project's target folder.
const RECORD: &str = "own-launcher.json";
/// The folder a launcher that comes as a ZIP is unpacked into, in the project's target folder.
const FOLDER: &str = "own-launcher";

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Record {
    /// The release it came from.
    tag: String,
    asset: String,
    /// The program, relative to the project's target folder.
    program: PathBuf,
}

/// Whether a file name is a launcher's: it says "launcher" and is not a setup, an uninstaller,
/// an updater or a crash reporter that only travels with one.
pub(crate) fn is_launcher_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("launcher")
        && !["setup", "install", "update", "crash", "helper"]
            .iter()
            .any(|word| name.contains(word))
}

fn is_program(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

/// The launcher among the files the project installed under `target`, at most four folders
/// down: not `play`, the program Play starts (OpenScarlett's Play already is its launcher).
pub(crate) fn installed(target: &Path, play: Option<&Path>) -> Option<PathBuf> {
    if let Some(record) = read(target) {
        let program = target.join(&record.program);
        if program.is_file() {
            return Some(program);
        }
    }
    let same = |path: &Path| {
        play.is_some_and(|play| {
            let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            canon(play) == canon(path)
        })
    };
    let mut found: Vec<(usize, PathBuf)> = Vec::new();
    walk(target, 0, &mut |depth, path| {
        let named = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_launcher_name);
        if named && is_program(path) && !same(path) {
            found.push((depth, path.to_path_buf()));
        }
    });
    found.sort();
    found.into_iter().next().map(|(_, path)| path)
}

fn walk(dir: &Path, depth: usize, on_file: &mut dyn FnMut(usize, &Path)) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        match entry.file_type() {
            // Cargo's own folders hold build scripts and dependencies, never the project's app.
            Ok(kind) if kind.is_dir() => {
                if !matches!(
                    name.as_str(),
                    "build" | "deps" | "incremental" | ".fingerprint"
                ) {
                    walk(&path, depth + 1, on_file);
                }
            }
            Ok(_) => on_file(depth, &path),
            Err(_) => {}
        }
    }
}

/// The launcher in a project's release: a Windows program or ZIP named like a launcher, not
/// `installed_asset` (the file the project itself was installed from: AmericasLauncher's).
///
/// `source_app` says the project's source has a launcher app of its own (see `has_source_app`).
/// Only then, and only when no asset is named like a launcher, is the project's portable
/// Windows ZIP taken: Absinth ships `absinth-launcher.exe` inside `absinth-win64.zip`, and a
/// build from source never makes it.
pub(crate) fn in_release<'a>(
    assets: &'a [Asset],
    installed_asset: Option<&str>,
    source_app: bool,
) -> Option<&'a Asset> {
    let other_system = |name: &str| {
        ["linux", "macos", "darwin", "osx", "arm64", "aarch64"]
            .iter()
            .any(|word| name.contains(word))
    };
    let named = assets
        .iter()
        .filter(|asset| Some(asset.name.as_str()) != installed_asset)
        .filter(|asset| is_launcher_name(&asset.name))
        .filter(|asset| {
            let name = asset.name.to_ascii_lowercase();
            (name.ends_with(".exe") || name.ends_with(".zip")) && !other_system(&name)
        })
        // A plain program before a ZIP: it sits beside the game program, as such launchers expect.
        .min_by_key(|asset| !asset.name.to_ascii_lowercase().ends_with(".exe"));
    named.or_else(|| {
        if !source_app {
            return None;
        }
        // Never a setup (it asks for its own folder, not the project's), never source.
        assets.iter().find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            Some(asset.name.as_str()) != installed_asset
                && name.ends_with(".zip")
                && name.contains("win")
                && !other_system(&name)
                && !["setup", "install", "source", "src", "symbols"]
                    .iter()
                    .any(|word| name.contains(word))
        })
    })
}

/// Whether the project's source has an app of its own named like a launcher: a folder with
/// "launcher" in its name holding a Tauri app (Absinth's `launcher/src-tauri`). It is the
/// sign that the project has a launcher a build of its program does not make.
pub(crate) fn has_source_app(repo: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(repo) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.is_dir()
            && entry
                .file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("launcher")
            && (path.join("tauri.conf.json").is_file()
                || path.join("src-tauri").join("tauri.conf.json").is_file())
    })
}

fn read(target: &Path) -> Option<Record> {
    serde_json::from_slice(&std::fs::read(target.join(RECORD)).ok()?).ok()
}

/// The release tag of the launcher fetched for the project under `target`, if one was.
pub(crate) fn fetched_tag(target: &Path) -> Option<String> {
    read(target).map(|record| record.tag)
}

/// Downloads `asset` from release `tag` and puts it in place: a program beside `beside` (the
/// folder of the program Play starts, where a launcher such as Vesper's looks for its game
/// program), a ZIP unpacked into its own folder under `target`. Returns the launcher.
pub(crate) fn fetch(
    asset: &Asset,
    tag: &str,
    target: &Path,
    beside: &Path,
    say: &dyn Fn(String),
) -> Result<PathBuf, String> {
    let partial = target.join(format!("{}.part", asset.name));
    std::fs::create_dir_all(target).map_err(|error| error.to_string())?;
    release::download(asset, &partial, say)?;
    let result = place(asset, &partial, target, beside);
    let _ = std::fs::remove_file(&partial);
    let program = result?;
    let record = Record {
        tag: tag.to_owned(),
        asset: asset.name.clone(),
        program: program
            .strip_prefix(target)
            .map_err(|_| format!("{} is outside the project's folder.", program.display()))?
            .to_path_buf(),
    };
    let bytes = serde_json::to_vec(&record).map_err(|error| error.to_string())?;
    std::fs::write(target.join(RECORD), bytes)
        .map_err(|error| format!("Could not record the launcher: {error}"))?;
    Ok(program)
}

fn place(asset: &Asset, file: &Path, target: &Path, beside: &Path) -> Result<PathBuf, String> {
    if asset.name.to_ascii_lowercase().ends_with(".exe") {
        if !crate::build_zip::valid_component(&asset.name) {
            return Err(format!("{} is not a safe file name.", asset.name));
        }
        let to = beside.join(&asset.name);
        std::fs::copy(file, &to)
            .map_err(|error| format!("Could not put {} in place: {error}", asset.name))?;
        return Ok(to);
    }
    let folder = target.join(FOLDER);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)
            .map_err(|error| format!("Could not replace the old launcher: {error}"))?;
    }
    let stem = asset.name.trim_end_matches(".zip").trim_end_matches(".ZIP");
    match crate::build_zip::extract(file, &folder, &[stem])? {
        // A ZIP of the whole project (Absinth's) holds the launcher beside the game program,
        // and extraction may name either: the launcher is the file named like one.
        crate::build_zip::Extracted::Program(program) => match installed(&folder, None) {
            Some(launcher) => Ok(launcher),
            // A ZIP named like a launcher keeps what extraction chose.
            None if is_launcher_name(&asset.name) => Ok(program),
            None => {
                let _ = std::fs::remove_dir_all(&folder);
                Err(format!("{} holds no launcher.", asset.name))
            }
        },
        crate::build_zip::Extracted::Source => {
            let _ = std::fs::remove_dir_all(&folder);
            Err(format!("{} holds source code, not a launcher.", asset.name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.into(),
            url: format!("https://github.com/o/r/releases/download/v1/{name}"),
            size: 1,
            digest: None,
        }
    }

    #[test]
    fn a_release_offers_its_launcher_but_not_the_project_itself() {
        // Vesper v0.9.1: the game program and its launcher, each also in the ZIP.
        let vesper = [
            asset("SHA256SUMS.txt"),
            asset("Vesper-v0.9.1-win64.zip"),
            asset("vesper.exe"),
            asset("VesperLauncher.exe"),
        ];
        assert_eq!(
            in_release(&vesper, None, false).unwrap().name,
            "VesperLauncher.exe"
        );
        // XSEmu v0.2.5: the launcher only as a ZIP.
        let xsemu = [
            asset("xsemu-manifest.json"),
            asset("XSEmu.exe"),
            asset("XSEmuCore-windows.zip"),
            asset("XSEmuLauncher-windows.zip"),
        ];
        assert_eq!(
            in_release(&xsemu, None, false).unwrap().name,
            "XSEmuLauncher-windows.zip"
        );
        // A project that is itself a launcher, installed from that very file.
        let americas = [asset("AmericasLauncher-v2.0.6-win-x64.zip")];
        assert!(in_release(
            &americas,
            Some("AmericasLauncher-v2.0.6-win-x64.zip"),
            false
        )
        .is_none());
        // Setups, other systems and other files are not a launcher to open.
        let others = [
            asset("Launcher-Setup.exe"),
            asset("launcher-linux.zip"),
            asset("launcher-macos-arm64.zip"),
            asset("launcher.json"),
            asset("FurrVI_1.0.18_x64-setup.exe"),
        ];
        assert!(in_release(&others, None, false).is_none());
    }

    #[test]
    fn the_installed_launcher_is_found_but_not_the_program_play_starts() {
        let root = std::env::temp_dir().join(format!("vil-own-launcher-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let release = root.join("release");
        std::fs::create_dir_all(release.join("build").join("x")).unwrap();
        std::fs::write(release.join("vesper.exe"), b"MZ").unwrap();
        // A build script's folder is not the project's app.
        std::fs::write(release.join("build").join("x").join("launcher.exe"), b"MZ").unwrap();
        assert_eq!(installed(&root, Some(&release.join("vesper.exe"))), None);
        std::fs::write(release.join("VesperLauncher.exe"), b"MZ").unwrap();
        assert_eq!(
            installed(&root, Some(&release.join("vesper.exe"))),
            Some(release.join("VesperLauncher.exe"))
        );
        // OpenScarlett: Play already starts its launcher, so there is no other to open.
        let app = root.join("from-release").join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::remove_file(release.join("VesperLauncher.exe")).unwrap();
        std::fs::write(app.join("OpenScarlettLauncher.exe"), b"MZ").unwrap();
        assert_eq!(
            installed(&root, Some(&app.join("OpenScarlettLauncher.exe"))),
            None
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_fetched_launcher_is_found_through_its_record() {
        let root = std::env::temp_dir().join(format!("vil-own-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join(FOLDER).join("XSEmuLauncher").join("bin");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("XSEmuLauncher.exe"), b"MZ").unwrap();
        let record = Record {
            tag: "v0.2.5".into(),
            asset: "XSEmuLauncher-windows.zip".into(),
            program: PathBuf::from(FOLDER).join("XSEmuLauncher/bin/XSEmuLauncher.exe"),
        };
        std::fs::write(root.join(RECORD), serde_json::to_vec(&record).unwrap()).unwrap();
        assert_eq!(
            installed(&root, None),
            Some(folder.join("XSEmuLauncher.exe"))
        );
        assert_eq!(fetched_tag(&root).as_deref(), Some("v0.2.5"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_project_zip_is_the_launcher_only_when_its_source_has_a_launcher_app() {
        // Absinth v0.7.5: the launcher is inside the portable ZIP; the setup picks its own folder.
        let absinth = [
            asset("absinth-linux-x86_64.tar.gz"),
            asset("Absinth-Setup.exe"),
            asset("absinth-win64.zip"),
            asset("SHA256SUMS.txt"),
        ];
        assert_eq!(
            in_release(&absinth, None, true).unwrap().name,
            "absinth-win64.zip"
        );
        // Without a launcher app in the source, a project's ZIP is not offered as a launcher.
        assert!(in_release(&absinth, None, false).is_none());
        // The ZIP the project was installed from, setups, source and other systems never are.
        assert!(in_release(&absinth, Some("absinth-win64.zip"), true).is_none());
        let others = [
            asset("Absinth-Setup.exe"),
            asset("absinth-source.zip"),
            asset("absinth-win-arm64.zip"),
            asset("absinth-linux.zip"),
        ];
        assert!(in_release(&others, None, true).is_none());
        // A launcher-named asset still wins over the project's ZIP.
        let both = [asset("proj-win64.zip"), asset("ProjLauncher.exe")];
        assert_eq!(
            in_release(&both, None, true).unwrap().name,
            "ProjLauncher.exe"
        );
    }

    #[test]
    fn a_launcher_app_in_the_source_is_recognised() {
        let root = std::env::temp_dir().join(format!("vil-own-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("crates")).unwrap();
        assert!(!has_source_app(&root));
        // A folder named like a launcher without an app in it is not one.
        std::fs::create_dir_all(root.join("launcher")).unwrap();
        assert!(!has_source_app(&root));
        std::fs::create_dir_all(root.join("launcher").join("src-tauri")).unwrap();
        std::fs::write(root.join("launcher/src-tauri/tauri.conf.json"), b"{}").unwrap();
        assert!(has_source_app(&root));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_project_zip_gives_its_launcher_not_its_game_program() {
        let root = std::env::temp_dir().join(format!("vil-own-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("absinth-win64.zip");
        {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            let options = zip::write::SimpleFileOptions::default();
            for name in ["absinth.exe", "absinth-launcher.exe"] {
                zip.start_file(name, options).unwrap();
                zip.write_all(b"MZ").unwrap();
            }
            zip.finish().unwrap();
        }
        let target = root.join("target");
        let beside = root.join("beside");
        std::fs::create_dir_all(&beside).unwrap();
        // `fetch` makes the target folder before it places anything in it.
        std::fs::create_dir_all(&target).unwrap();
        let full = asset("absinth-win64.zip");
        let program = place(&full, &zip_path, &target, &beside).unwrap();
        assert_eq!(program, target.join(FOLDER).join("absinth-launcher.exe"));
        // A ZIP with no launcher in it is refused and leaves nothing behind.
        let bare = root.join("bare-win64.zip");
        {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&bare).unwrap());
            zip.start_file("bare.exe", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"MZ").unwrap();
            zip.finish().unwrap();
        }
        let error = place(&asset("bare-win64.zip"), &bare, &target, &beside).unwrap_err();
        assert!(error.contains("holds no launcher"), "{error}");
        assert!(!target.join(FOLDER).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Online: fetches Vesper's launcher from its latest release, as Open does.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn vesper_s_launcher_is_fetched_beside_its_program() {
        let latest = release::latest("monte-alt/vesper").unwrap().unwrap();
        let asset = in_release(&latest.assets, None, false).unwrap();
        let root = std::env::temp_dir().join(format!("vil-own-fetch-{}", std::process::id()));
        let beside = root.join("release");
        std::fs::create_dir_all(&beside).unwrap();
        let program = fetch(asset, &latest.tag, &root, &beside, &|_| {}).unwrap();
        assert_eq!(program, beside.join("VesperLauncher.exe"));
        assert_eq!(std::fs::read(&program).unwrap()[..2], *b"MZ");
        assert_eq!(installed(&root, None), Some(program));
        assert_eq!(fetched_tag(&root), Some(latest.tag));
        std::fs::remove_dir_all(root).unwrap();
    }
}
