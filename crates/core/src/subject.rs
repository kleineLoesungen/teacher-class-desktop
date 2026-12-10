//! Fächer: ein Name, sonst nichts.
//!
//! Ein Fach ordnet Prüfungen und Textvorschläge einander zu: Beim Bewerten
//! einer Prüfung erscheinen die Vorschläge ihres Fachs und die ohne Fach
//! ([`crate::suggestion`]). Beides ist optional.

use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::error::{Error, Result, Validator};
use crate::{ids, timestamp};

/// Längster Name eines Fachs.
pub const NAME_MAX: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Subject {
    pub id: Uuid,
    pub name: String,
    /// Wie viele Vorschläge diesem Fach gehören.
    #[ts(type = "number")]
    pub suggestion_count: i64,
    /// Wie viele Prüfungen diesem Fach zugeordnet sind.
    #[ts(type = "number")]
    pub exam_count: i64,
    #[serde(with = "crate::timestamp::serde_rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

/// Was von außen hereinkommt — ungeprüft.
#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct SubjectInput {
    pub name: String,
}

impl SubjectInput {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    fn clean(self) -> Result<SubjectInput> {
        let name = self.name.trim().to_string();
        let mut v = Validator::new();
        v.require(!name.is_empty(), "name", "darf nicht leer sein");
        v.require(
            name.chars().count() <= NAME_MAX,
            "name",
            format!("darf höchstens {NAME_MAX} Zeichen lang sein"),
        );
        v.finish()?;
        Ok(SubjectInput { name })
    }
}

const SELECT: &str = "SELECT s.id, s.name, s.created_at, \
     (SELECT count(*) FROM suggestions g WHERE g.subject_id = s.id), \
     (SELECT count(*) FROM exams e WHERE e.subject_id = s.id) FROM subjects s";

/// Alphabetisch.
pub fn list(conn: &Connection) -> Result<Vec<Subject>> {
    let mut stmt = conn.prepare(&format!("{SELECT} ORDER BY s.name COLLATE NOCASE"))?;
    let rows = stmt.query_map([], from_row)?;
    rows.collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .collect()
}

pub fn get(conn: &Connection, id: Uuid) -> Result<Subject> {
    conn.query_row(
        &format!("{SELECT} WHERE s.id = ?1"),
        [id.to_string()],
        from_row,
    )
    .optional()?
    .ok_or(Error::NotFound)?
}

pub fn create(conn: &Connection, input: SubjectInput) -> Result<Subject> {
    let input = input.clean()?;
    ensure_unique(conn, &input.name, None)?;
    let id = Uuid::now_v7();
    conn.execute(
        "INSERT INTO subjects (id, name, created_at) VALUES (?1, ?2, ?3)",
        rusqlite::params![
            id.to_string(),
            input.name,
            timestamp::to_text(timestamp::now())
        ],
    )?;
    tracing::debug!(%id, "Fach angelegt");
    get(conn, id)
}

/// Benennt das Fach um. Prüfungen und Vorschläge behalten es.
pub fn update(conn: &Connection, id: Uuid, input: SubjectInput) -> Result<Subject> {
    let input = input.clean()?;
    get(conn, id)?;
    ensure_unique(conn, &input.name, Some(id))?;
    conn.execute(
        "UPDATE subjects SET name = ?2 WHERE id = ?1",
        rusqlite::params![id.to_string(), input.name],
    )?;
    get(conn, id)
}

/// Löscht das Fach. Seine Prüfungen bleiben ohne Fach, seine Vorschläge werden
/// zu Vorschlägen ohne Fach — gibt es denselben Text dort schon, bleibt er
/// einmal. Verloren geht kein Text.
pub fn delete(conn: &Connection, id: Uuid) -> Result<()> {
    get(conn, id)?;
    let sid = id.to_string();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM suggestions WHERE subject_id = ?1 AND EXISTS (\
             SELECT 1 FROM suggestions o WHERE o.subject_id IS NULL \
             AND o.kind = suggestions.kind AND o.text = suggestions.text)",
        [&sid],
    )?;
    tx.execute(
        "UPDATE suggestions SET subject_id = NULL WHERE subject_id = ?1",
        [&sid],
    )?;
    tx.execute(
        "UPDATE exams SET subject_id = NULL WHERE subject_id = ?1",
        [&sid],
    )?;
    tx.execute("DELETE FROM subjects WHERE id = ?1", [&sid])?;
    tx.commit()?;
    tracing::debug!(%id, "Fach gelöscht");
    Ok(())
}

/// Findet ein Fach an seinem Namen (ohne Beachtung der Groß-/Kleinschreibung)
/// oder an seiner Kennung bzw. einem eindeutigen Ende davon.
pub fn resolve(conn: &Connection, needle: &str) -> Result<Uuid> {
    let by_name: Option<String> = conn
        .query_row(
            "SELECT id FROM subjects WHERE name = ?1 COLLATE NOCASE",
            [needle.trim()],
            |r| r.get(0),
        )
        .optional()?;
    match by_name {
        Some(id) => ids::parse(&id),
        None => ids::resolve(conn, ids::Table::Subjects, needle),
    }
}

/// Ob es das Fach gibt; für die Prüfung von Eingaben anderer Module.
pub(crate) fn exists(conn: &Connection, id: Uuid) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM subjects WHERE id = ?1",
            [id.to_string()],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Denselben Namen (ohne Beachtung der Groß-/Kleinschreibung) gibt es nur einmal.
fn ensure_unique(conn: &Connection, name: &str, own: Option<Uuid>) -> Result<()> {
    let other: Option<String> = conn
        .query_row(
            "SELECT id FROM subjects WHERE name = ?1 COLLATE NOCASE AND id != ?2",
            rusqlite::params![name, own.map(|i| i.to_string()).unwrap_or_default()],
            |r| r.get(0),
        )
        .optional()?;
    let mut v = Validator::new();
    v.require(other.is_none(), "name", "Dieses Fach gibt es schon");
    v.finish()
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Result<Subject>> {
    let id: String = row.get(0)?;
    let created_at: String = row.get(2)?;
    Ok((|| {
        Ok(Subject {
            id: ids::parse(&id)?,
            name: row.get(1)?,
            created_at: timestamp::from_text(&created_at)?,
            suggestion_count: row.get(3)?,
            exam_count: row.get(4)?,
        })
    })())
}
