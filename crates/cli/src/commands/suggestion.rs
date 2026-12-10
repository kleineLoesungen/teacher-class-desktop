use anyhow::Result;
use teacher_class_core::App;
use teacher_class_core::subject;
use teacher_class_core::suggestion::{self, SuggestKind, SuggestionInput};

use crate::args::SuggestionCommand;
use crate::output::Out;

pub fn run(cmd: SuggestionCommand, app: &App, out: &Out) -> Result<()> {
    match cmd {
        SuggestionCommand::List {
            subject: needle,
            general,
            remark,
            note,
        } => {
            let only = needle
                .map(|s| subject::resolve(app.conn(), &s))
                .transpose()?;
            // Nur auswählen, was gezeigt wird; die Liste selbst kommt aus core.
            let list: Vec<_> = suggestion::list(app.conn())?
                .into_iter()
                .filter(|s| only.is_none_or(|id| s.subject_id == Some(id)))
                .filter(|s| !general || s.subject_id.is_none())
                .filter(|s| !remark || s.kind == SuggestKind::Remark)
                .filter(|s| !note || s.kind == SuggestKind::Note)
                .collect();
            out.suggestion_list(&list, &subject::list(app.conn())?);
            Ok(())
        }

        SuggestionCommand::Add {
            text,
            subject: needle,
            remark,
        } => {
            let subject_id = needle
                .map(|s| subject::resolve(app.conn(), &s))
                .transpose()?;
            let kind = if remark {
                SuggestKind::Remark
            } else {
                SuggestKind::Note
            };
            let created = suggestion::create(
                app.conn(),
                SuggestionInput {
                    kind,
                    text,
                    subject_id,
                },
            )?;
            out.done(
                format!("Angelegt: {}  {}", Out::short_id(created.id), created.text),
                &created,
            );
            Ok(())
        }

        SuggestionCommand::Edit {
            id,
            text,
            subject: needle,
            general,
        } => {
            let id = suggestion::resolve_id(app.conn(), &id)?;
            let current = suggestion::get(app.conn(), id)?;
            // Nicht angegebene Felder behalten ihren Wert.
            let subject_id = match (needle, general) {
                (Some(s), _) => Some(subject::resolve(app.conn(), &s)?),
                (None, true) => None,
                (None, false) => current.subject_id,
            };
            let updated = suggestion::update(
                app.conn(),
                id,
                SuggestionInput {
                    kind: current.kind,
                    text: text.unwrap_or(current.text),
                    subject_id,
                },
            )?;
            out.done(format!("Geändert: {}", updated.text), &updated);
            Ok(())
        }

        SuggestionCommand::Rm { id } => {
            let id = suggestion::resolve_id(app.conn(), &id)?;
            let existing = suggestion::get(app.conn(), id)?;
            suggestion::delete(app.conn(), id)?;
            out.done(format!("Gelöscht: {}", existing.text), &existing);
            Ok(())
        }
    }
}
