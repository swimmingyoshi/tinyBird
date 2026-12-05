//! Where the desktop app looks for the BIOS and ROMs, and where it keeps
//! saves, save states and screenshots.
//!
//! Every folder can be chosen in Settings > Paths, and every one has a default
//! that is what the app always did: saves and states beside the ROM, ROMs in
//! `./roms`, the BIOS at `./gba_bios.bin`. Moving the save folder must not
//! hide the saves already made, so reads fall back to the old place beside the
//! ROM when the chosen folder has nothing yet; writes always go to the chosen
//! folder, so a game's save moves over the first time it is written.

use std::path::{Path, PathBuf};

/// The size of the GBA BIOS, which every genuine dump has.
pub const BIOS_SIZE: usize = 16 * 1024;

/// The BIOS file looked for beside the app when none was chosen.
pub const DEFAULT_BIOS: &str = "gba_bios.bin";

/// The ROM folder looked in when none was chosen.
pub const DEFAULT_ROM_DIR: &str = "roms";

/// The screenshot folder used when none was chosen.
pub const DEFAULT_SCREENSHOT_DIR: &str = "stream-data/screenshots";

fn stem(rom: &Path) -> String {
    rom.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "savestate".to_string())
}

/// `name` in `dir`, or beside the ROM when there is no folder.
fn in_dir_or_beside(rom: &Path, dir: Option<&Path>, name: String) -> PathBuf {
    match dir {
        Some(dir) => dir.join(name),
        None => rom.with_file_name(name),
    }
}

/// Where the cartridge save for `rom` is written.
pub fn save_file(rom: &Path, dir: Option<&Path>) -> PathBuf {
    in_dir_or_beside(rom, dir, format!("{}.sav", stem(rom)))
}

/// Where save-state `slot` for `rom` is written. Slot 1 keeps the plain
/// `.state` name it has always had.
pub fn state_file(rom: &Path, slot: u8, dir: Option<&Path>) -> PathBuf {
    let name = if slot <= 1 {
        format!("{}.state", stem(rom))
    } else {
        format!("{}.slot{slot}.state", stem(rom))
    };
    in_dir_or_beside(rom, dir, name)
}

/// The file to read: `chosen` if it exists, else `beside` (where it was kept
/// before a folder was chosen) if that exists, else `chosen`.
pub fn readable(chosen: PathBuf, beside: PathBuf) -> PathBuf {
    if !chosen.is_file() && beside.is_file() {
        beside
    } else {
        chosen
    }
}

/// The BIOS to load: the one named on the command line, else the one chosen
/// in Settings, else `./gba_bios.bin`, whichever comes first and exists. A
/// command-line path is returned even when missing, so its error is reported.
pub fn bios_file(cli: Option<PathBuf>, chosen: Option<&Path>) -> Option<PathBuf> {
    cli.or_else(|| chosen.filter(|path| path.is_file()).map(Path::to_path_buf))
        .or_else(|| {
            let beside = PathBuf::from(DEFAULT_BIOS);
            beside.is_file().then_some(beside)
        })
}

/// Why `bytes` cannot be a GBA BIOS, if it cannot.
pub fn check_bios(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() == BIOS_SIZE {
        Ok(())
    } else {
        Err(format!(
            "That file is {} bytes; a GBA BIOS is exactly 16 KB ({BIOS_SIZE} bytes)",
            bytes.len()
        ))
    }
}

/// Create the folder `path` goes in, so a chosen folder that was deleted or
/// never existed does not lose a save.
pub fn make_parent(path: &Path) -> std::io::Result<()> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => std::fs::create_dir_all(parent),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_folder_saves_and_states_sit_beside_the_rom() {
        let rom = Path::new("games/Emerald.gba");
        assert_eq!(save_file(rom, None), Path::new("games/Emerald.sav"));
        assert_eq!(state_file(rom, 1, None), Path::new("games/Emerald.state"));
        assert_eq!(
            state_file(rom, 3, None),
            Path::new("games/Emerald.slot3.state")
        );
    }

    #[test]
    fn a_chosen_folder_takes_the_same_names() {
        let rom = Path::new("games/Emerald.gba");
        let dir = Path::new("saves");
        assert_eq!(save_file(rom, Some(dir)), Path::new("saves/Emerald.sav"));
        assert_eq!(
            state_file(rom, 2, Some(dir)),
            Path::new("saves/Emerald.slot2.state")
        );
    }

    #[test]
    fn reads_fall_back_to_the_old_place_until_the_new_one_has_a_file() {
        let root = std::env::temp_dir().join(format!("tinybird-paths-{}", std::process::id()));
        let chosen = root.join("chosen/game.sav");
        let beside = root.join("beside/game.sav");
        make_parent(&chosen).unwrap();
        make_parent(&beside).unwrap();

        assert_eq!(readable(chosen.clone(), beside.clone()), chosen, "neither");
        std::fs::write(&beside, b"old").unwrap();
        assert_eq!(readable(chosen.clone(), beside.clone()), beside, "only old");
        std::fs::write(&chosen, b"new").unwrap();
        assert_eq!(readable(chosen.clone(), beside.clone()), chosen, "both");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_a_16_kb_file_passes_as_a_bios() {
        assert!(check_bios(&vec![0; BIOS_SIZE]).is_ok());
        let err = check_bios(&[0; 100]).unwrap_err();
        assert!(err.contains("100 bytes"), "{err}");
    }

    #[test]
    fn a_missing_chosen_bios_is_skipped_but_a_command_line_one_is_not() {
        let missing = Path::new("no/such/bios.bin");
        assert_eq!(
            bios_file(Some(missing.to_path_buf()), None).as_deref(),
            Some(missing)
        );
        // The working directory has no gba_bios.bin under `cargo test`.
        assert_eq!(bios_file(None, Some(missing)), None);
    }
}
