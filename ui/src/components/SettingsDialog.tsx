// Einstellungen. Dieselbe Datei, die `teacher-class config set` schreibt.
//
// Geprüft wird in Rust (Config::validate). Diese Ansicht zeigt nur an, was
// von dort als Feldfehler zurückkommt.

import { useState } from "react";
import type { AppInfo, Config, Theme } from "../bindings";
import { Dialog } from "./Dialog";
import { FieldMessage } from "./FieldMessage";

type Props = {
  config: Config;
  info: AppInfo | null;
  fieldMessage: (field: string) => string | undefined;
  onSave: (config: Config) => void;
  /** Den Speicherort wählen: Dialog und Befehl liegen in App.tsx. */
  onUseDatabase: () => void;
  onCreateDatabase: () => void;
  onResetDatabase: () => void;
  /** Den Ordner der Datenbank im Dateimanager (Finder, Explorer, …) zeigen. */
  onRevealDatabase: () => void;
  onClose: () => void;
};

const THEMES: [Theme, string][] = [
  ["system", "Systemeinstellung"],
  ["light", "Hell"],
  ["dark", "Dunkel"],
];

export function SettingsDialog({
  config,
  info,
  fieldMessage,
  onSave,
  onUseDatabase,
  onCreateDatabase,
  onResetDatabase,
  onRevealDatabase,
  onClose,
}: Props) {
  const [draft, setDraft] = useState<Config>(config);

  return (
    <Dialog title="Einstellungen" onClose={onClose}>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          onSave(draft);
        }}
      >
        <label>
          Name der Anwendung
          <input
            value={draft.app_name}
            onChange={(e) => setDraft({ ...draft, app_name: e.target.value })}
            aria-describedby="app_name-error"
          />
        </label>
        <FieldMessage id="app_name-error" message={fieldMessage("app_name")} />

        <label>
          Aussehen
          <select
            value={draft.theme}
            onChange={(e) => setDraft({ ...draft, theme: e.target.value as Theme })}
          >
            {THEMES.map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>

        <label>
          Akzentfarbe
          <span className="row">
            <input
              type="color"
              aria-label="Akzentfarbe wählen"
              // Die Farbauswahl kennt nur #rrggbb. Solange im Textfeld etwas
              // Halbfertiges steht, zeigt sie die zuletzt gespeicherte Farbe.
              value={/^#[0-9a-f]{6}$/i.test(draft.accent) ? draft.accent : config.accent}
              onChange={(e) => setDraft({ ...draft, accent: e.target.value })}
            />
            <input
              className="grow"
              aria-label="Akzentfarbe"
              value={draft.accent}
              onChange={(e) => setDraft({ ...draft, accent: e.target.value })}
              aria-describedby="accent-error"
            />
          </span>
        </label>
        <FieldMessage id="accent-error" message={fieldMessage("accent")} />

        <fieldset className="db-location">
          <legend>Speicherort der Datenbank</legend>
          <p className="muted">{info?.db_file}</p>
          <span className="row">
            <button type="button" onClick={onRevealDatabase}>
              Im Ordner zeigen
            </button>
            <button type="button" onClick={onUseDatabase}>
              Vorhandene wählen …
            </button>
            <button type="button" onClick={onCreateDatabase}>
              Neue anlegen …
            </button>
            {config.db_file !== null && (
              <button type="button" className="ghost" onClick={onResetDatabase}>
                Standardort
              </button>
            )}
          </span>
          <FieldMessage id="db_file-error" message={fieldMessage("db_file")} />
        </fieldset>

        {info && (
          <dl className="info">
            <dt>Fassung</dt>
            <dd>{info.version}</dd>
            <dt>Einstellungen</dt>
            <dd>{info.config_file}</dd>
            <dt>Protokoll</dt>
            <dd>{info.log_file}</dd>
          </dl>
        )}

        <div className="actions">
          <button type="button" className="ghost" onClick={onClose}>
            Abbrechen
          </button>
          <button type="submit" className="primary">
            Übernehmen
          </button>
        </div>
      </form>
    </Dialog>
  );
}
