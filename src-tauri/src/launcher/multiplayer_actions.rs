//! The window's Multiplayer actions (multiplayer.rs): the tab, installing and removing a
//! project's client, turning a Keystone client on for a build, opening a client, the server.

use super::*;
use crate::multiplayer::{self as mp, How};

impl App {
    /// The player's installed builds, each with its runtime and program folder.
    fn mp_builds(&self) -> Vec<mp::Build> {
        self.all_projects()
            .iter()
            .filter(|p| self.installed_on_disk(p))
            .filter_map(|p| {
                let exe = project_exe(p).ok()?;
                Some(mp::Build {
                    key: project_key(&p.repo),
                    repo: p.repo.clone(),
                    name: p.name.clone(),
                    runtime: crate::launch_profile::runtime_of(&p.repo, &exe).to_owned(),
                    folder: exe.parent()?.to_path_buf(),
                    exe: exe.clone(),
                })
            })
            .collect()
    }

    /// What the browser needs, taken while the launcher is held (main.rs reads the lists after).
    pub(crate) fn mp_servers_ask(&self) -> mp::ServersAsk {
        mp::ServersAsk::new(&self.mp_builds())
    }

    /// What the online checks and the Join sheet need.
    pub(crate) fn mp_context(&self) -> mp::online::Context {
        let builds = self.mp_builds();
        mp::online::Context {
            ws: workspace(),
            game: PathBuf::from(&self.saved.game_dir),
            ask: mp::ServersAsk::new(&builds),
            builds,
            chosen: self.saved.mp_build.clone(),
            name: self.saved.mp_name.clone(),
            streamer: self.saved.streamer_mode,
            public_ack: self.saved.mp_public_ack,
            allowed: self.saved.mp_privacy_allowed.clone(),
        }
    }

    /// The name other players see: checked (never the PC's or the user's name); empty clears it.
    pub(super) fn mp_set_name(&mut self, name: &str) -> Result<(), String> {
        if name.trim().is_empty() {
            self.saved.mp_name = None;
            return Ok(());
        }
        self.saved.mp_name = Some(mp::privacy::check_name(name)?);
        Ok(())
    }

    /// The player lets `project`'s client do `what` (on), or has the launcher turn it off again.
    /// Only items the launcher turns off, and never the name.
    pub(super) fn mp_privacy_allow(
        &mut self,
        project: &str,
        what: mp::privacy::What,
        on: bool,
    ) -> Result<(), String> {
        let e = mp::entry(project)?;
        if !mp::privacy::can_allow(e, what) {
            return Err(msg_str!(
                "The launcher does not turn this off, so there is nothing to allow."
            )
            .into());
        }
        if on {
            self.saved
                .mp_privacy_allowed
                .entry(e.id.clone())
                .or_default()
                .insert(what);
        } else if let Some(set) = self.saved.mp_privacy_allowed.get_mut(&e.id) {
            set.remove(&what);
            if set.is_empty() {
                self.saved.mp_privacy_allowed.remove(&e.id);
            }
        }
        Ok(())
    }

    /// Streamer mode is on (the CLI masks its `mp` output).
    pub(crate) fn mp_streamer(&self) -> bool {
        self.saved.streamer_mode
    }

    pub(crate) fn mp_changed(&self) -> mp::Changed {
        let ctx = self.ctx.clone();
        std::sync::Arc::new(move || ctx.request_repaint())
    }

    pub(super) fn mp_view(&self) -> mp::View {
        let builds = self.mp_builds();
        let ws = workspace();
        let inputs = mp::Inputs {
            ws: &ws,
            game: Path::new(&self.saved.game_dir),
            keystone: crate::keystone::find().is_some(),
            builds: &builds,
            on: &self.saved.mp_builds,
        };
        mp::view(&inputs, &self.mp_context(), self.mp_changed())
    }

    pub(super) fn mp_install(&self, id: &str) -> Result<(), String> {
        mp::install(
            id,
            workspace(),
            PathBuf::from(&self.saved.game_dir),
            self.mp_changed(),
        )
    }

    /// Play of `repo` loads this Keystone client, or not. On: every other multiplayer client is
    /// turned off (`keystone disable`), this one on (`keystone enable`), and the build's Keystone
    /// mods switch on. Off for its last build: `keystone disable`.
    pub(super) fn mp_set_build(&mut self, id: &str, repo: &str, on: bool) -> Result<(), String> {
        let e = mp::entry(id)?;
        if e.client.how != How::Keystone {
            return Err(msg_str!("This client is not loaded through Keystone.").into());
        }
        if !mp::KEYSTONE_CLIENTS {
            return Err(msg_str!("Not available yet.").into());
        }
        let p = self.project(repo)?;
        let key = project_key(&p.repo);
        let game = PathBuf::from(&self.saved.game_dir);
        if !on {
            let left = self.saved.mp_builds.get_mut(id).is_some_and(|keys| {
                keys.remove(&key);
                !keys.is_empty()
            });
            if !left {
                self.saved.mp_builds.remove(id);
                if mp::mod_place(&game, id).is_some_and(|(_, on)| on) {
                    self.keystone_command(&["disable", id])?;
                }
            }
            return Ok(());
        }
        let exe = project_exe(&p)?;
        if !mp::runs_on(e, crate::launch_profile::runtime_of(&p.repo, &exe)) {
            return Err(msg_str!("This project does not run on that build.").into());
        }
        if !crate::launch_profile::larp_family(&p.repo, &exe) {
            return Err(msg_str!(
                "Keystone loads mods into larp and its forks only, so this client can't be loaded for that build."
            )
            .into());
        }
        let Some((_, enabled)) = mp::mod_place(&game, id) else {
            return Err(msg_str!("Install the client first.").into());
        };
        for other in mp::keystone_clients().filter(|o| o.id != id) {
            if mp::mod_place(&game, &other.id).is_some_and(|(_, on)| on) {
                self.keystone_command(&["disable", &other.id])?;
            }
            self.saved.mp_builds.remove(&other.id);
        }
        if !enabled {
            self.keystone_command(&["enable", id])?;
        }
        self.saved.keystone_mods.insert(key.clone());
        self.saved
            .mp_builds
            .entry(id.to_owned())
            .or_default()
            .insert(key);
        Ok(())
    }

    /// Opens a client: a launcher client's own program; an overlay client from the build's
    /// folder (`repo`, else the first installed build it runs on).
    pub(super) fn mp_open(&self, id: &str, repo: Option<&str>) -> Result<(), String> {
        let e = mp::entry(id)?;
        match e.client.how {
            How::Launcher => mp::open_client(e, &workspace()),
            How::Overlay => {
                let builds = self.mp_builds();
                let wanted = repo.map(project_key);
                let build = builds
                    .iter()
                    .filter(|b| mp::runs_on(e, &b.runtime))
                    .find(|b| wanted.as_ref().is_none_or(|key| *key == b.key))
                    .ok_or_else(|| {
                        String::from(msg_str!("Install a build this project runs on first."))
                    })?;
                mp::open_overlay(e, &workspace(), build)
            }
            How::Keystone => Err(msg_str!(
                "This client loads with the game: turn it on for a build, then press Play."
            )
            .into()),
            How::Listed => Err(msg!(
                "The launcher can't install {name}: see its page for how to get it.",
                name = e.name
            )),
        }
    }

    pub(super) fn mp_server_install(&self, id: &str) -> Result<(), String> {
        mp::server_install(id, workspace(), self.mp_changed())
    }

    pub(super) fn mp_server(&self, id: &str, on: bool) -> Result<(), String> {
        mp::entry(id)?;
        if on {
            mp::server_start(id, &workspace())
        } else {
            mp::server_stop(id);
            Ok(())
        }
    }

    /// Takes the client and the server out: Keystone `disable` first when the client is on.
    pub(super) fn mp_remove(&mut self, id: &str) -> Result<(), String> {
        let e = mp::entry(id)?;
        let game = PathBuf::from(&self.saved.game_dir);
        if mp::KEYSTONE_CLIENTS
            && e.client.how == How::Keystone
            && mp::mod_place(&game, id).is_some_and(|(_, on)| on)
            && crate::keystone::find().is_some()
        {
            self.keystone_command(&["disable", id])?;
        }
        mp::remove(e, &workspace(), &game)?;
        self.saved.mp_builds.remove(id);
        Ok(())
    }

    /// Opens one of the project's logs (a file, or its folder) as the Logs list numbers them.
    pub(super) fn mp_open_log(&self, id: &str, index: usize) -> Result<(), String> {
        let e = mp::entry(id)?;
        let builds = self.mp_builds();
        let ws = workspace();
        let inputs = mp::Inputs {
            ws: &ws,
            game: Path::new(&self.saved.game_dir),
            keystone: false,
            builds: &builds,
            on: &self.saved.mp_builds,
        };
        let path = mp::log_at(e, &inputs, index)?;
        if path.is_dir() {
            crate::platform::open_folder(&path)
        } else {
            crate::platform::open_url(&path.display().to_string())
        }
    }
}

#[test]
fn settings_from_before_multiplayer_still_load() {
    let saved: Saved =
        serde_json::from_str(r#"{"keystone_mods":["skuza-oss/vodka"],"game_dir":"G:\\game"}"#)
            .unwrap();
    assert!(saved.mp_builds.is_empty());
    let again = serde_json::to_string(&saved).unwrap();
    assert!(!again.contains("mp_builds"));
    let saved: Saved = serde_json::from_str(
        r#"{"mp_builds":{"traidy2222.fastermp":["skuza-oss/vodka"]},"keystone_mods":["skuza-oss/vodka"]}"#,
    )
    .unwrap();
    assert!(saved.mp_builds["traidy2222.fastermp"].contains("skuza-oss/vodka"));
    assert!(serde_json::to_string(&saved).unwrap().contains("mp_builds"));
}

#[test]
fn settings_from_before_multiplayer_privacy_still_load() {
    use crate::multiplayer::privacy::What;
    let saved: Saved =
        serde_json::from_str(r#"{"mp_build":"skuza-oss/vodka","game_dir":"G:\\game"}"#).unwrap();
    assert!(saved.mp_name.is_none() && !saved.streamer_mode && !saved.mp_public_ack);
    assert!(saved.mp_privacy_allowed.is_empty());
    let again = serde_json::to_string(&saved).unwrap();
    for key in [
        "mp_name",
        "streamer_mode",
        "mp_public_ack",
        "mp_privacy_allowed",
    ] {
        assert!(!again.contains(key), "{key}");
    }
    let saved: Saved = serde_json::from_str(
        r#"{"mp_name":"Lucia","streamer_mode":true,"mp_public_ack":true,"mp_privacy_allowed":{"vi-mp.vi-mp":["discord-presence"]}}"#,
    )
    .unwrap();
    assert_eq!(saved.mp_name.as_deref(), Some("Lucia"));
    assert!(saved.streamer_mode && saved.mp_public_ack);
    assert!(saved.mp_privacy_allowed["vi-mp.vi-mp"].contains(&What::DiscordPresence));
    let again = serde_json::to_string(&saved).unwrap();
    let back: Saved = serde_json::from_str(&again).unwrap();
    assert_eq!(back.mp_name.as_deref(), Some("Lucia"));
    assert!(back.mp_privacy_allowed["vi-mp.vi-mp"].contains(&What::DiscordPresence));
}
