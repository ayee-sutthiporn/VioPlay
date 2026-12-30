//! Offers the app to Windows as a player of video files and of songs, each on its own switch, for this user only. Windows does not let a program make itself
//! the default: this puts it in "Open with" and in Settings › Default apps, where the viewer picks it.
//! The key names are the ones the .NET app used, so turning this on takes over from it.

use std::{io, path::Path};
use winreg::{enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE}, RegKey};

pub const SOFTWARE: &str = "Software";
pub const EXTENSIONS: [&str; 4] = ["mp4", "mkv", "avi", "mov"];
pub use crate::playlist::AUDIO;
const APP: &str = "VioPlay";

fn command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// Windows shows one icon per registered type, so each extension is a type of its own.
fn id(extension: &str) -> String {
    format!("{APP}.{extension}")
}

pub fn registered(root: &str, exe: &Path, extensions: &[&str]) -> bool {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let listed = user.open_subkey(format!(r"{root}\RegisteredApplications")).and_then(|k| k.get_value::<String, _>(APP)).is_ok();
    listed && extensions.iter().all(|x| {
        user.open_subkey(format!(r"{root}\Classes\{}\shell\open\command", id(x)))
            .and_then(|k| k.get_value::<String, _>(""))
            .is_ok_and(|c| c.eq_ignore_ascii_case(&command(exe)))
    })
}

pub fn register(root: &str, exe: &Path, icons: &Path, extensions: &[&str]) -> io::Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let capabilities = format!(r"{root}\{APP}\Capabilities");
    let (about, _) = user.create_subkey(&capabilities)?;
    about.set_value("ApplicationName", &APP)?;
    about.set_value("ApplicationDescription", &APP)?;
    let (types, _) = about.create_subkey("FileAssociations")?;
    for x in extensions {
        let (kind, _) = user.create_subkey(format!(r"{root}\Classes\{}", id(x)))?;
        kind.set_value("", &APP)?;
        let icon = format!("\"{}\",0", icons.join(format!("{x}.ico")).display());
        kind.create_subkey("DefaultIcon")?.0.set_value("", &icon)?;
        kind.create_subkey(r"shell\open\command")?.0.set_value("", &command(exe))?;
        types.set_value(format!(".{x}"), &id(x))?;
        user.create_subkey(format!(r"{root}\Classes\.{x}\OpenWithProgids"))?.0.set_value(id(x), &"")?;
    }
    thumbnails(root)?;
    user.create_subkey(format!(r"{root}\RegisteredApplications"))?.0.set_value(APP, &capabilities)
}

/// Thumbnails of our types lose the film-strip border, and carry the type's own icon in the corner.
/// Types that are not registered are left alone.
pub fn thumbnails(root: &str) -> io::Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    for x in EXTENSIONS.iter().chain(&AUDIO) {
        let Ok(kind) = user.open_subkey(format!(r"{root}\Classes\{}", id(x))) else { continue };
        // the path comes from what is registered, not from where this run keeps its data
        let icon: String = kind.open_subkey("DefaultIcon")?.get_value("")?;
        let file = icon.trim_start_matches('"').split('"').next().unwrap_or_default();
        let (kind, _) = user.create_subkey(format!(r"{root}\Classes\{}", id(x)))?;
        kind.set_value("Treatment", &0u32)?;
        kind.set_value("TypeOverlay", &file)?;
    }
    Ok(())
}

/// Takes these types back; the app leaves Windows' list only when none of its types is left.
pub fn unregister(root: &str, extensions: &[&str]) -> io::Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let gone = |result: io::Result<()>| match result {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    for x in extensions {
        gone(user.delete_subkey_all(format!(r"{root}\Classes\{}", id(x))))?;
        // only our own entry: the key belongs to Windows and other players
        if let Ok(open_with) = user.open_subkey_with_flags(format!(r"{root}\Classes\.{x}\OpenWithProgids"), KEY_SET_VALUE) {
            gone(open_with.delete_value(id(x)))?;
        }
    }
    let types = format!(r"{root}\{APP}\Capabilities\FileAssociations");
    if let Ok(types) = user.open_subkey_with_flags(&types, KEY_READ | KEY_SET_VALUE) {
        for x in extensions {
            gone(types.delete_value(format!(".{x}")))?;
        }
        if types.enum_values().next().is_some() {
            return Ok(());
        }
    }
    gone(user.delete_subkey_all(format!(r"{root}\{APP}")))?;
    if let Ok(apps) = user.open_subkey_with_flags(format!(r"{root}\RegisteredApplications"), KEY_SET_VALUE) {
        gone(apps.delete_value(APP))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_every_type_and_takes_back_only_its_own() {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let root = format!(r"Software\VioPlayTest-{}", std::process::id());
        let (exe, icons) = (Path::new(r"C:\app\vioplay.exe"), Path::new(r"C:\data\icons"));
        let (other, _) = user.create_subkey(format!(r"{root}\Classes\.mp4\OpenWithProgids")).unwrap();
        other.set_value("Other.Player", &"").unwrap();

        assert!(!registered(&root, exe, &EXTENSIONS));
        register(&root, exe, icons, &EXTENSIONS).unwrap();
        assert!(registered(&root, exe, &EXTENSIONS));
        assert!(!registered(&root, Path::new(r"C:\elsewhere\vioplay.exe"), &EXTENSIONS));
        let command: String = user.open_subkey(format!(r"{root}\Classes\VioPlay.mkv\shell\open\command")).unwrap().get_value("").unwrap();
        assert_eq!(command, "\"C:\\app\\vioplay.exe\" \"%1\"");
        let kind = user.open_subkey(format!(r"{root}\Classes\VioPlay.mkv")).unwrap();
        assert_eq!(kind.get_value::<u32, _>("Treatment").unwrap(), 0);
        assert_eq!(kind.get_value::<String, _>("TypeOverlay").unwrap(), r"C:\data\icons\mkv.ico");
        drop(kind);

        unregister(&root, &EXTENSIONS).unwrap();
        assert!(!registered(&root, exe, &EXTENSIONS));
        assert!(user.open_subkey(format!(r"{root}\Classes\VioPlay.mkv")).is_err());
        assert!(other.get_value::<String, _>("Other.Player").is_ok());
        user.delete_subkey_all(&root).unwrap();
    }

    #[test]
    fn songs_and_videos_are_taken_back_one_without_the_other() {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let root = format!(r"Software\VioPlayTest-songs-{}", std::process::id());
        let (exe, icons) = (Path::new(r"C:\app\vioplay.exe"), Path::new(r"C:\data\icons"));
        register(&root, exe, icons, &EXTENSIONS).unwrap();
        register(&root, exe, icons, &AUDIO).unwrap();
        unregister(&root, &EXTENSIONS).unwrap();
        assert!(registered(&root, exe, &AUDIO));
        assert!(!registered(&root, exe, &EXTENSIONS));
        unregister(&root, &AUDIO).unwrap();
        assert!(user.open_subkey(format!(r"{root}\VioPlay")).is_err());
        user.delete_subkey_all(&root).unwrap();
    }
}
