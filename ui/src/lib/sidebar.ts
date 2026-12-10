// Ob die Seitenleiste offen ist — eine Einstellung nur dieser Oberfläche.
//
// Die Kommandozeile hat keine Seitenleiste; deshalb steht das nicht in
// config.toml, sondern im Speicher des Webviews. Fehlt er (Tests, gesperrter
// Speicher), ist die Leiste offen.

const KEY = "teacher-class.sidebar-open";

export function loadSidebarOpen(): boolean {
  try {
    return window.localStorage.getItem(KEY) !== "0";
  } catch {
    return true;
  }
}

export function saveSidebarOpen(open: boolean): void {
  try {
    window.localStorage.setItem(KEY, open ? "1" : "0");
  } catch {
    // Ohne Speicher bleibt es bei dieser Sitzung.
  }
}
