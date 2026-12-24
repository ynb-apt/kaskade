//! Was nur unter Unix geht, an einer Stelle: Besitzer, Dateirechte und Prozesse als anderer User.
//! Auf anderen Systemen (Windows) tun diese Funktionen nichts: Dort gibt es weder sudo noch das
//! VPN, und kaskade läuft ohnehin als der angemeldete User.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;
use std::process::Command;

/// Datei oder Ordner dem User geben (unter sudo).
pub fn chown(path: &Path, (uid, gid): (u32, u32)) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::chown(path, Some(uid), Some(gid))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, uid, gid);
        Ok(())
    }
}

/// Rechte setzen, z. B. 0o600.
pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Ok(())
    }
}

/// Rechte einer offenen Datei setzen; eine schon vorhandene Datei behält sonst ihre alten.
pub fn set_file_mode(file: &File, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        let _ = (file, mode);
        Ok(())
    }
}

/// Dürfen andere die Datei lesen oder schreiben? Ohne Unix-Rechte: nein (Windows: Benutzerprofil).
pub fn others_can_access(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o077 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        false
    }
}

/// UID des Besitzers; None ohne Unix.
pub fn owner(meta: &fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(meta.uid())
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}

/// Neue Dateien gleich mit diesen Rechten anlegen.
pub fn create_mode(opts: &mut OpenOptions, mode: u32) -> &mut OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(mode)
    }
    #[cfg(not(unix))]
    {
        let _ = mode;
        opts
    }
}

/// Prozess als dieser User starten (unter sudo).
pub fn run_as(cmd: &mut Command, (uid, gid): (u32, u32)) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.uid(uid).gid(gid)
    }
    #[cfg(not(unix))]
    {
        let _ = (uid, gid);
        cmd
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn modes() {
        let dir = std::env::temp_dir().join(format!("kaskade-sys-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a");
        let f = create_mode(OpenOptions::new().write(true).create_new(true), 0o600).open(&p).unwrap();
        assert!(!others_can_access(&fs::metadata(&p).unwrap()));
        set_file_mode(&f, 0o644).unwrap();
        assert!(others_can_access(&fs::metadata(&p).unwrap()));
        set_mode(&p, 0o600).unwrap();
        assert!(!others_can_access(&fs::metadata(&p).unwrap()));
        fs::remove_dir_all(&dir).unwrap();
    }
}
