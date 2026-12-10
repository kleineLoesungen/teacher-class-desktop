use anyhow::Result;
use teacher_class_core::App;
use teacher_class_core::subject::{self, SubjectInput};

use super::confirm::confirm;
use crate::args::SubjectCommand;
use crate::output::Out;

pub fn run(cmd: SubjectCommand, app: &App, out: &Out) -> Result<()> {
    match cmd {
        SubjectCommand::List => {
            out.subjects(&subject::list(app.conn())?);
            Ok(())
        }

        SubjectCommand::Add { name } => {
            let created = subject::create(app.conn(), SubjectInput::new(name))?;
            out.done(
                format!("Angelegt: {}  {}", Out::short_id(created.id), created.name),
                &created,
            );
            Ok(())
        }

        SubjectCommand::Rename {
            subject: needle,
            name,
        } => {
            let id = subject::resolve(app.conn(), &needle)?;
            let updated = subject::update(app.conn(), id, SubjectInput::new(name))?;
            out.done(format!("Umbenannt: {}", updated.name), &updated);
            Ok(())
        }

        SubjectCommand::Rm {
            subject: needle,
            yes,
        } => {
            let id = subject::resolve(app.conn(), &needle)?;
            let existing = subject::get(app.conn(), id)?;
            if !yes
                && !confirm(&format!(
                    "Fach „{}\u{201c} löschen? {} Prüfungen und {} Vorschläge bleiben, ohne Fach.",
                    existing.name, existing.exam_count, existing.suggestion_count
                ))?
            {
                if !out.json {
                    println!("Abgebrochen.");
                }
                return Ok(());
            }
            subject::delete(app.conn(), id)?;
            out.done(format!("Gelöscht: {}", existing.name), &existing);
            Ok(())
        }
    }
}
