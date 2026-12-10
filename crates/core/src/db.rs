//! Verbindung zur SQLite-Datei und Schemastand.
//!
//! Die Migrationen liegen als nummerierte `.sql`-Dateien in
//! `crates/core/migrations/` und werden über `include_str!` ins Binary
//! einkompiliert. Damit braucht das ausgelieferte Programm die Dateien nicht
//! mehr — eine Desktop-Anwendung hat kein Verzeichnis, aus dem sie sie lesen
//! könnte.
//!
//! **Eine Migration, die einmal veröffentlicht wurde, wird nie geändert.**
//! Sie ist auf fremden Rechnern bereits gelaufen. Änderungen kommen als neue
//! Datei mit der nächsten Nummer.
//!
//! Bevor eine vorhandene Datei auf einen neueren Stand gebracht wird, entsteht
//! daneben eine **Sicherungskopie** des alten Stands (`klassen.sqlite3.v6.bak`,
//! die Zahl ist der alte Schemastand). Gelingt die Kopie nicht, wird auch nicht
//! migriert. Eine vorhandene Sicherung wird nie überschrieben.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations, SchemaVersion};

use crate::error::{Error, Result};

const SQL: [&str; 8] = [
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_klassen.sql"),
    include_str!("../migrations/0003_pruefungen.sql"),
    include_str!("../migrations/0004_bewertung.sql"),
    include_str!("../migrations/0005_archiv.sql"),
    include_str!("../migrations/0006_abschluss.sql"),
    include_str!("../migrations/0007_varianten.sql"),
    include_str!("../migrations/0008_vorschlaege.sql"),
];

static MIGRATIONS: LazyLock<Migrations<'static>> =
    LazyLock::new(|| Migrations::new(SQL.iter().map(|sql| M::up(sql)).collect()));

/// Der Schemastand, den dieses Programm herstellt.
pub const SCHEMA_VERSION: usize = SQL.len();

/// Wo die Sicherung des Schemastands `version` von `db_file` liegt.
pub fn backup_file(db_file: &Path, version: usize) -> PathBuf {
    let mut name = db_file.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".v{version}.bak"));
    db_file.with_file_name(name)
}

/// Öffnet die Datei, legt sie bei Bedarf an und bringt das Schema auf Stand.
pub fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let mut conn = Connection::open(path)?;
    // WAL erlaubt Lesen während geschrieben wird. Für eine Anwendung, deren
    // Oberfläche und Kommandozeile gleichzeitig laufen können, ist das der
    // Unterschied zwischen "geht" und "database is locked".
    conn.pragma_update(None, "journal_mode", "WAL")?;
    backup_before_migration(&conn, path)?;
    prepare(&mut conn)?;
    Ok(conn)
}

/// Sichert eine Datei mit Daten, bevor eine neue Migration sie ändert.
/// `VACUUM INTO` schreibt einen in sich stimmigen Stand, auch im WAL-Betrieb.
fn backup_before_migration(conn: &Connection, path: &Path) -> Result<()> {
    let version = match MIGRATIONS.current_version(conn)? {
        SchemaVersion::Inside(v) => v.get(),
        // Neue, leere Datei (nichts zu sichern) oder ein Stand aus einer
        // neueren Fassung (dann bricht die Migration ohnehin ab).
        SchemaVersion::NoneSet | SchemaVersion::Outside(_) => return Ok(()),
    };
    if version >= SCHEMA_VERSION {
        return Ok(());
    }
    let backup = backup_file(path, version);
    if backup.exists() {
        return Ok(());
    }
    let target = backup.to_str().ok_or_else(|| Error::Io {
        path: backup.clone(),
        source: std::io::Error::other("Pfad ist kein gültiger Text"),
    })?;
    conn.execute("VACUUM INTO ?1", [target])?;
    tracing::info!(file = %backup.display(), version, "Datenbank vor der Migration gesichert");
    Ok(())
}

/// Eine leere Datenbank im Arbeitsspeicher. Für Tests.
pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    prepare(&mut conn)?;
    Ok(conn)
}

fn prepare(conn: &mut Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    // Statt sofort mit "database is locked" abzubrechen, fünf Sekunden warten.
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    MIGRATIONS.to_latest(conn)?;
    Ok(())
}

/// Prüft, dass die eingebauten Migrationen in sich stimmig sind.
///
/// Läuft als Test mit, damit ein Tippfehler im SQL beim `just check` auffällt
/// und nicht erst beim ersten Start auf einem fremden Rechner.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrationen_sind_gueltig() {
        assert!(MIGRATIONS.validate().is_ok());
    }

    #[test]
    fn frische_datenbank_hat_das_schema() {
        let conn = open_in_memory().unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM classes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
}
