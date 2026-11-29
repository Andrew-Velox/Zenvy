//! "Start with PC": whether the agent comes up by itself after login. Uses the user's own systemd, nothing as root.

use std::path::PathBuf;
use std::process::Command;

const HELPER: &str = "zenvy-autostart.service";
const HELPER_UNIT: &str = include_str!("../../../packaging/systemd/zenvy-autostart.service");
const AGENT: &str = "zenvyd.service";

/// Runs `systemctl --user …`; `None` when there is no systemctl to run.
fn systemctl(args: &[&str]) -> Option<bool> {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .output()
        .ok()
        .map(|o| o.status.success())
}

fn helper_path() -> Result<PathBuf, String> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or("HOME is not set")?;
    Ok(config.join("systemd/user").join(HELPER))
}

/// `None` when this system has no systemd to ask.
pub fn is_on() -> Option<bool> {
    if systemctl(&["is-enabled", "--quiet", HELPER])? {
        return Some(true);
    }
    // enabled by hand: that only starts at login where the desktop activates graphical-session.target
    Some(
        systemctl(&["is-enabled", "--quiet", AGENT])?
            && systemctl(&["is-active", "--quiet", "graphical-session.target"])?,
    )
}

fn run(args: &[&str]) -> Result<(), String> {
    match systemctl(args) {
        Some(true) => Ok(()),
        _ => Err(format!("systemctl --user {} did not work", args.join(" "))),
    }
}

pub fn set(on: bool) -> Result<(), String> {
    let path = helper_path()?;
    if on {
        if systemctl(&["cat", AGENT]) != Some(true) {
            return Err("Install the agent's service first (packaging/install.sh)".into());
        }
        let dir = path.parent().ok_or("No folder for the service")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::write(&path, HELPER_UNIT).map_err(|e| e.to_string())?;
        run(&["daemon-reload"])?;
        run(&["enable", HELPER])
    } else {
        if path.exists() {
            run(&["disable", HELPER])?;
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            run(&["daemon-reload"])?;
        }
        if systemctl(&["is-enabled", "--quiet", AGENT]) == Some(true) {
            run(&["disable", AGENT])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helper_starts_at_login_and_starts_the_agent() {
        assert!(HELPER_UNIT.contains("WantedBy=default.target"));
        assert!(HELPER_UNIT.contains(&format!("systemctl --user start {AGENT}")));
    }

    /// Changes the real user systemd, so it only runs when asked for: `cargo test -p zenvy-gui -- --ignored`.
    /// It needs the switch to be off and leaves it off.
    #[test]
    #[ignore]
    fn the_switch_turns_on_and_off_for_real() {
        assert_eq!(is_on(), Some(false), "switch it off before running this");
        set(true).unwrap();
        assert_eq!(is_on(), Some(true));
        set(false).unwrap();
        assert_eq!(is_on(), Some(false));
        assert!(!helper_path().unwrap().exists());
    }
}
