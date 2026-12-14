//! The window's Keystone actions (keystone.rs): the Mods tab, each larp-family build's mods
//! switch, and the commands it runs on the game folder's mods.

use super::*;

impl App {
    /// The installed larp-family builds, the ones Keystone loads mods into, with their switch.
    fn keystone_builds(&self) -> Vec<crate::keystone::BuildView> {
        self.all_projects()
            .iter()
            .filter(|p| self.installed_on_disk(p))
            .filter(|p| {
                project_exe(p).is_ok_and(|exe| crate::launch_profile::larp_family(&p.repo, &exe))
            })
            .map(|p| crate::keystone::BuildView {
                repo: p.repo.clone(),
                name: p.name.clone(),
                on: self.saved.keystone_mods.contains(&project_key(&p.repo)),
            })
            .collect()
    }

    pub(super) fn keystone_view(&self) -> crate::keystone::View {
        crate::keystone::view(Path::new(&self.saved.game_dir), self.keystone_builds())
    }

    /// Keystone's program when Play loads its mods for `p`: the player turned them on for it
    /// and Keystone is on this PC. Whether `p` is larp-family is told at Play, from its program.
    pub(super) fn keystone_for_play(&self, p: &Project) -> Option<PathBuf> {
        if !self.saved.keystone_mods.contains(&project_key(&p.repo)) {
            return None;
        }
        crate::keystone::find().map(|found| found.program)
    }

    pub(super) fn set_keystone_build(&mut self, repo: &str, on: bool) -> Result<(), String> {
        let p = self.project(repo)?;
        let key = project_key(&p.repo);
        if on {
            self.saved.keystone_mods.insert(key);
        } else {
            self.saved.keystone_mods.remove(&key);
        }
        Ok(())
    }

    /// Runs a Keystone command on the game folder's mods (`enable`, `disable`, `fix`, `log`).
    /// The mod id in `args` is checked first: only Keystone's own ids become arguments.
    pub(super) fn keystone_command(&self, args: &[&str]) -> Result<serde_json::Value, String> {
        if !cfg!(windows) {
            return Err(msg_str!("Keystone runs on Windows only.").into());
        }
        if args.get(1).is_some_and(|id| !crate::keystone::is_id(id)) {
            return Err(msg_str!("That is not a Keystone mod id.").into());
        }
        let found = crate::keystone::find()
            .ok_or_else(|| String::from(msg_str!("Keystone is not installed.")))?;
        let game = crate::keystone::mods_folder(Path::new(&self.saved.game_dir))?;
        let game = game.parent().map(Path::to_path_buf).unwrap_or(game);
        crate::keystone::run(&found.program, &game, args)
    }

    /// Opens a mod's log (Keystone's own without an id) in the system's text viewer.
    pub(super) fn open_keystone_log(&self, id: Option<&str>) -> Result<(), String> {
        let mut args = vec!["log"];
        args.extend(id);
        let answer = self.keystone_command(&args)?;
        let file = answer["file"]
            .as_str()
            .map(PathBuf::from)
            .filter(|file| file.is_file())
            .ok_or_else(|| String::from(msg_str!("There is no log for this mod yet.")))?;
        crate::platform::open_url(&file.display().to_string())
    }
}

#[test]
fn settings_from_before_keystone_still_load() {
    let saved: Saved = serde_json::from_str(
        r#"{"vicemods_presets":{"belobug/victory-belobug-amd":"p1"},"keystone_mods":["skuza-oss/vodka"]}"#,
    )
    .unwrap();
    assert!(saved.keystone_mods.contains("skuza-oss/vodka"));
    let again = serde_json::to_string(&saved).unwrap();
    assert!(!again.contains("vicemods") && again.contains("keystone_mods"));
}
