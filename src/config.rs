use std::fs;
use std::io::Write;
use std::path::PathBuf;

use crate::app::ViewMode;
use crate::input::{DEFAULT_REFRESH_MS, MAX_REFRESH_MS, MIN_REFRESH_MS};
use crate::process::model::SortColumn;

#[cfg(test)]
use std::cell::RefCell;

#[cfg(test)]
thread_local! {
    static TEST_CONFIG_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn set_test_config_dir(dir: Option<PathBuf>) {
    TEST_CONFIG_DIR.with(|slot| *slot.borrow_mut() = dir);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub cpu_cores_expanded: bool,
    pub show_full_command: bool,
    pub show_io: bool,
    pub show_pid: bool,
    pub sort: SortColumn,
    pub sort_desc: bool,
    pub view: ViewMode,
    pub refresh_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cpu_cores_expanded: false,
            show_full_command: true,
            show_io: false,
            show_pid: true,
            sort: SortColumn::Cpu,
            sort_desc: true,
            view: ViewMode::Table,
            refresh_ms: DEFAULT_REFRESH_MS,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };

        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };

        parse(&contents).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = config_path() else {
            return Ok(());
        };

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut file = fs::File::create(path)?;
        write!(
            file,
            "cpu_cores_expanded = {}\nshow_full_command = {}\nshow_io = {}\nshow_pid = {}\nsort = \"{}\"\nsort_desc = {}\nview = \"{}\"\nrefresh_ms = {}\n",
            self.cpu_cores_expanded,
            self.show_full_command,
            self.show_io,
            self.show_pid,
            self.sort.config_key(),
            self.sort_desc,
            self.view.config_key(),
            self.refresh_ms
        )?;
        Ok(())
    }
}

/// Tests only read/write a config dir they set explicitly, never the
/// developer's real one.
#[cfg(test)]
fn config_dir() -> Option<PathBuf> {
    TEST_CONFIG_DIR.with(|slot| slot.borrow().clone())
}

#[cfg(not(test))]
fn config_dir() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("toppy"));
        }
    }

    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config").join("toppy"))
}

fn config_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("config.toml"))
}

fn parse(contents: &str) -> Option<Config> {
    let mut config = Config::default();

    for line in contents.lines() {
        let line = line.split('#').next()?.trim();
        if line.is_empty() {
            continue;
        }

        let (key, value) = line.split_once('=')?;
        let (key, value) = (key.trim(), value.trim());
        if key == "sort" {
            config.sort = SortColumn::from_config_key(value.trim_matches('"'))?;
            continue;
        }
        if key == "view" {
            config.view = ViewMode::from_config_key(value.trim_matches('"'))?;
            continue;
        }
        if key == "refresh_ms" {
            config.refresh_ms = value
                .parse::<u64>()
                .ok()?
                .clamp(MIN_REFRESH_MS, MAX_REFRESH_MS);
            continue;
        }

        let field = match key {
            "cpu_cores_expanded" => &mut config.cpu_cores_expanded,
            "show_full_command" => &mut config.show_full_command,
            "show_io" => &mut config.show_io,
            "show_pid" => &mut config.show_pid,
            "sort_desc" => &mut config.sort_desc,
            _ => continue,
        };

        *field = match value {
            "true" => true,
            "false" => false,
            _ => return None,
        };
    }

    Some(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cpu_cores_expanded() {
        let cfg = parse("cpu_cores_expanded = true\n").unwrap();
        assert!(cfg.cpu_cores_expanded);

        let cfg = parse("# comment\ncpu_cores_expanded = false\n").unwrap();
        assert!(!cfg.cpu_cores_expanded);
    }

    #[test]
    fn parse_show_full_command() {
        let cfg = parse("cpu_cores_expanded = true\n").unwrap();
        assert!(cfg.show_full_command, "defaults to true when missing");

        let cfg = parse("cpu_cores_expanded = false\nshow_full_command = false\n").unwrap();
        assert!(!cfg.show_full_command);
    }

    #[test]
    fn parse_rejects_invalid_values() {
        assert!(parse("cpu_cores_expanded = maybe").is_none());
    }

    #[test]
    fn parse_show_io_defaults_off_when_missing() {
        let cfg = parse("cpu_cores_expanded = true\n").unwrap();
        assert!(!cfg.show_io);

        let cfg = parse("show_io = true\n").unwrap();
        assert!(cfg.show_io);
    }

    #[test]
    fn parse_sort_defaults_to_cpu_descending() {
        let cfg = parse("show_io = true\n").unwrap();
        assert_eq!(cfg.sort, SortColumn::Cpu);
        assert!(cfg.sort_desc);
    }

    #[test]
    fn parse_sort_column_and_direction() {
        let cfg = parse("sort = \"mem\"\nsort_desc = false\n").unwrap();
        assert_eq!(cfg.sort, SortColumn::Mem);
        assert!(!cfg.sort_desc);

        assert!(parse("sort = \"bogus\"").is_none());
    }

    #[test]
    fn parse_view_and_refresh() {
        let cfg = parse("show_io = true\n").unwrap();
        assert_eq!(cfg.view, ViewMode::Table);
        assert_eq!(cfg.refresh_ms, DEFAULT_REFRESH_MS);

        let cfg = parse("view = \"grouped\"\nrefresh_ms = 2500\n").unwrap();
        assert_eq!(cfg.view, ViewMode::Grouped);
        assert_eq!(cfg.refresh_ms, 2500);

        assert_eq!(parse("refresh_ms = 5").unwrap().refresh_ms, MIN_REFRESH_MS);
        assert!(parse("view = \"bogus\"").is_none());
        assert!(parse("refresh_ms = fast").is_none());
    }

    #[test]
    fn save_round_trips_every_field() {
        let dir = std::env::temp_dir().join(format!("toppy-cfg-{}", std::process::id()));
        set_test_config_dir(Some(dir.clone()));
        let config = Config {
            cpu_cores_expanded: true,
            show_full_command: false,
            show_io: true,
            show_pid: false,
            sort: SortColumn::Mem,
            sort_desc: false,
            view: ViewMode::Tree,
            refresh_ms: 3000,
        };
        config.save().unwrap();
        assert_eq!(Config::load(), config);
        set_test_config_dir(None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
