//! Textvorschläge für die Bewertung: Begründungen und Abschluss-Sätze.
//!
//! Die Vorschläge stehen in einer eigenen Liste, die sich zentral anlegen,
//! ändern und löschen lässt. Ein Vorschlag kann einem Fach gehören
//! ([`crate::subject`]); ohne Fach gilt er für jede Prüfung. Beim Bewerten
//! erscheinen die Vorschläge des Prüfungsfachs und die ohne Fach
//! ([`crate::grading::suggest`]).
//!
//! Wer beim Bewerten einen neuen Text speichert, legt ihn damit auch als
//! Vorschlag an, mit dem Fach der Prüfung ([`remember`]). Gelöscht wird ein
//! Vorschlag nur hier; der Text in der Bewertung bleibt.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::error::{Error, Result, Validator};
use crate::grading::NOTE_MAX;
use crate::{ids, subject, timestamp};

/// Wofür ein Vorschlag gedacht ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SuggestKind {
    /// Begründung zu einem Prüfkriterium.
    Note,
    /// Abschluss-Satz.
    Remark,
}

impl SuggestKind {
    fn as_str(self) -> &'static str {
        match self {
            SuggestKind::Note => "note",
            SuggestKind::Remark => "remark",
        }
    }

    fn parse(text: &str) -> Result<SuggestKind> {
        match text {
            "note" => Ok(SuggestKind::Note),
            "remark" => Ok(SuggestKind::Remark),
            other => Err(Error::Corrupt(format!(
                "unbekannte Art eines Vorschlags: {other:?}"
            ))),
        }
    }

    /// Wie oft jeder Text dieser Art in Bewertungen steht.
    fn uses(self, conn: &Connection) -> Result<HashMap<String, u32>> {
        let sql = match self {
            SuggestKind::Note => {
                "SELECT note, count(*) FROM exam_scores WHERE note <> '' GROUP BY note"
            }
            SuggestKind::Remark => "SELECT text, count(*) FROM exam_remarks GROUP BY text",
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Suggestion {
    pub id: Uuid,
    pub kind: SuggestKind,
    pub text: String,
    /// Das Fach; `None` = gilt für jede Prüfung.
    pub subject_id: Option<Uuid>,
    /// Wie oft der Text in Bewertungen steht, über alle Prüfungen.
    pub uses: u32,
    #[serde(with = "crate::timestamp::serde_rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

/// Was von außen hereinkommt — ungeprüft.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct SuggestionInput {
    pub kind: SuggestKind,
    pub text: String,
    /// Das Fach; leer = ohne Fach.
    #[serde(default)]
    pub subject_id: Option<Uuid>,
}

impl SuggestionInput {
    fn clean(self, conn: &Connection) -> Result<SuggestionInput> {
        let text = self.text.trim().to_string();
        let mut v = Validator::new();
        v.require(!text.is_empty(), "text", "darf nicht leer sein");
        v.require(
            text.chars().count() <= NOTE_MAX,
            "text",
            format!("darf höchstens {NOTE_MAX} Zeichen lang sein"),
        );
        if let Some(id) = self.subject_id {
            v.require(
                subject::exists(conn, id)?,
                "subject_id",
                "dieses Fach gibt es nicht",
            );
        }
        v.finish()?;
        Ok(SuggestionInput { text, ..self })
    }
}

const SELECT: &str = "SELECT id, kind, text, subject_id, created_at FROM suggestions";

/// Alle Vorschläge: erst die Begründungen, dann die Abschluss-Sätze, jeweils
/// alphabetisch.
pub fn list(conn: &Connection) -> Result<Vec<Suggestion>> {
    let mut stmt = conn.prepare(&format!(
        "{SELECT} ORDER BY kind = 'remark', text COLLATE NOCASE, text"
    ))?;
    let rows: Vec<Suggestion> = stmt
        .query_map([], from_row)?
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .collect::<Result<_>>()?;
    let notes = SuggestKind::Note.uses(conn)?;
    let remarks = SuggestKind::Remark.uses(conn)?;
    Ok(rows
        .into_iter()
        .map(|mut s| {
            let uses = if s.kind == SuggestKind::Note {
                &notes
            } else {
                &remarks
            };
            s.uses = uses.get(&s.text).copied().unwrap_or(0);
            s
        })
        .collect())
}

pub fn get(conn: &Connection, id: Uuid) -> Result<Suggestion> {
    let mut found = conn
        .query_row(
            &format!("{SELECT} WHERE id = ?1"),
            [id.to_string()],
            from_row,
        )
        .optional()?
        .ok_or(Error::NotFound)??;
    found.uses = found
        .kind
        .uses(conn)?
        .get(&found.text)
        .copied()
        .unwrap_or(0);
    Ok(found)
}

pub fn create(conn: &Connection, input: SuggestionInput) -> Result<Suggestion> {
    let input = input.clean(conn)?;
    ensure_unique(conn, &input, None)?;
    let id = Uuid::now_v7();
    insert(conn, id, &input)?;
    tracing::debug!(%id, "Vorschlag angelegt");
    get(conn, id)
}

/// Ändert Text, Art oder Fach. Bewertungen, in denen der alte Text steht,
/// bleiben, wie sie sind.
pub fn update(conn: &Connection, id: Uuid, input: SuggestionInput) -> Result<Suggestion> {
    let input = input.clean(conn)?;
    get(conn, id)?;
    ensure_unique(conn, &input, Some(id))?;
    conn.execute(
        "UPDATE suggestions SET kind = ?2, text = ?3, subject_id = ?4 WHERE id = ?1",
        rusqlite::params![
            id.to_string(),
            input.kind.as_str(),
            input.text,
            input.subject_id.map(|s| s.to_string())
        ],
    )?;
    get(conn, id)
}

/// Löscht den Vorschlag. Texte in Bewertungen bleiben.
pub fn delete(conn: &Connection, id: Uuid) -> Result<()> {
    let changed = conn.execute("DELETE FROM suggestions WHERE id = ?1", [id.to_string()])?;
    if changed == 0 {
        return Err(Error::NotFound);
    }
    tracing::debug!(%id, "Vorschlag gelöscht");
    Ok(())
}

pub fn resolve_id(conn: &Connection, needle: &str) -> Result<Uuid> {
    ids::resolve(conn, ids::Table::Suggestions, needle)
}

/// Merkt sich einen beim Bewerten gespeicherten Text als Vorschlag mit dem
/// Fach der Prüfung — außer es gibt ihn dort oder ohne Fach schon. Der Text
/// ist bereits geprüft und getrimmt.
pub(crate) fn remember(
    conn: &Connection,
    kind: SuggestKind,
    text: &str,
    subject_id: Option<Uuid>,
) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    let subject = subject_id.map(|s| s.to_string());
    conn.execute(
        "INSERT INTO suggestions (id, kind, text, subject_id, created_at) \
         SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (\
             SELECT 1 FROM suggestions WHERE kind = ?2 AND text = ?3 \
             AND (subject_id IS NULL OR subject_id = ?4))",
        rusqlite::params![
            Uuid::now_v7().to_string(),
            kind.as_str(),
            text,
            subject,
            timestamp::to_text(timestamp::now())
        ],
    )?;
    Ok(())
}

/// Höchstzahl der Treffer von [`search`].
pub const SEARCH_MAX: usize = 8;

/// Die Vorschläge für eine Prüfung des Fachs `subject_id`: die des Fachs und
/// die ohne Fach, die alle Wörter von `query` enthalten (ohne Beachtung der
/// Groß-/Kleinschreibung). Die in Bewertungen häufigsten zuerst, bei Gleichstand
/// die des Fachs, dann alphabetisch. Ein Text, der genau so schon getippt ist,
/// wird nicht vorgeschlagen.
pub(crate) fn search(
    conn: &Connection,
    kind: SuggestKind,
    subject_id: Option<Uuid>,
    query: &str,
) -> Result<Vec<String>> {
    let typed = query.trim().to_lowercase();
    let words: Vec<&str> = typed.split_whitespace().collect();
    let mut stmt = conn.prepare(
        "SELECT text, subject_id IS NOT NULL FROM suggestions \
         WHERE kind = ?1 AND (subject_id IS NULL OR subject_id = ?2)",
    )?;
    let rows = stmt.query_map(
        rusqlite::params![kind.as_str(), subject_id.map(|s| s.to_string())],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)),
    )?;
    let mut found: HashMap<String, bool> = HashMap::new();
    for row in rows {
        let (text, own) = row?;
        let lower = text.to_lowercase();
        if lower == typed || !words.iter().all(|w| lower.contains(w)) {
            continue;
        }
        *found.entry(text).or_default() |= own;
    }
    let uses = kind.uses(conn)?;
    let mut list: Vec<(String, bool, u32)> = found
        .into_iter()
        .map(|(text, own)| {
            let n = uses.get(&text).copied().unwrap_or(0);
            (text, own, n)
        })
        .collect();
    list.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    Ok(list
        .into_iter()
        .take(SEARCH_MAX)
        .map(|(t, _, _)| t)
        .collect())
}

fn insert(conn: &Connection, id: Uuid, input: &SuggestionInput) -> Result<()> {
    conn.execute(
        "INSERT INTO suggestions (id, kind, text, subject_id, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            id.to_string(),
            input.kind.as_str(),
            input.text,
            input.subject_id.map(|s| s.to_string()),
            timestamp::to_text(timestamp::now())
        ],
    )?;
    Ok(())
}

/// Derselbe Text gibt es je Art und Fach nur einmal.
fn ensure_unique(conn: &Connection, input: &SuggestionInput, own: Option<Uuid>) -> Result<()> {
    let other: Option<String> = conn
        .query_row(
            "SELECT id FROM suggestions WHERE kind = ?1 AND text = ?2 \
             AND coalesce(subject_id, '') = coalesce(?3, '') AND id != ?4",
            rusqlite::params![
                input.kind.as_str(),
                input.text,
                input.subject_id.map(|s| s.to_string()),
                own.map(|i| i.to_string()).unwrap_or_default()
            ],
            |r| r.get(0),
        )
        .optional()?;
    let mut v = Validator::new();
    v.require(other.is_none(), "text", "Diesen Vorschlag gibt es schon");
    v.finish()
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Result<Suggestion>> {
    let id: String = row.get(0)?;
    let kind: String = row.get(1)?;
    let subject: Option<String> = row.get(3)?;
    let created_at: String = row.get(4)?;
    Ok((|| {
        Ok(Suggestion {
            id: ids::parse(&id)?,
            kind: SuggestKind::parse(&kind)?,
            text: row.get(2)?,
            subject_id: subject.as_deref().map(ids::parse).transpose()?,
            uses: 0,
            created_at: timestamp::from_text(&created_at)?,
        })
    })())
}
