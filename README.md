# Gideon's Autorenwerkstatt

Schreibprogramm für Romane und Theaterstücke in Rust: strukturierte Kapitel- und
Szenenverwaltung, Figurenprofile, Glossar, Timeline, Rechtschreib-/Grammatikprüfung,
Thesaurus, Rede- und Satzeichenerkennung, Kontinuitäts- und Stilanalyse,
Export in EPUB/PDF/Manuskriptformate sowie ein integrierter GitHub-Releases-Updater.
KI-Aufgaben laufen wahlweise über die Mistral-API oder ein lokal eingebettetes
Modell (llama.cpp, im Prozess – kein Ollama nötig).

Alle Funktionen sind vollständig über die grafische Oberfläche (GUI) bedienbar.

## Aufbau

```text
crates/
  core/         Datenmodell: Werk, Teil/Akt, Kapitel, Szene, Figur, Glossar, Timeline, Review
  storage/      Ordnerbasiertes Projektformat (work.json + scenes/*.md), Snapshots, Stats, Prompts, Settings
  editor/       Textbuffer, Edits, Satz-/Wortzählung, LCS-Zeilen-Diff
  analysis/     Stilmetriken, Rede-Erkennung, Satzeichen-Regeln, Wörterbuch-Rechtschreibung, OpenThesaurus, nlprule
  ai/           LlmProvider-Trait, MistralClient (SSE-Streaming, JSON-Schema), LocalLlama, Routing, Extraktion
  continuity/   Kontinuitätsprüfungen (POV, Aliase, Glossar, Timeline, Erstauftreten), Corkboard, Beat-Sheet, Serien-Kontext
  export/       EPUB 3 (ZIP), PDF-Writer, Markdown, Plain Text, Bühnenmanuskript, Trenn-Prüfliste
app/            Tauri 2: Rust-Backend + Updater + Native Dialoge + Web-Frontend (TypeScript/Vite)
```

## Projektformat

```text
<projekt>/
  work.json                  # Werk-Metadaten (Szenentexte ausgelassen), Formatversion 1
  scenes/<scene_id>.json     # Szenen-Metadaten
  scenes/<scene_id>.md       # Szenentext (Markdown, menschenlesbar & git-kompatibel)
  snapshots/<scene_id>/…md   # Text-Snapshots (neueste 50 je Szene)
  review.json                # Review-Queue (offene & erledigte Vorschläge)
  stats.json                 # Tägliche Wortzahlen & Tagesziel
  prompts.json               # Projektspezifische Prompt-Bibliothek
```

## Bedienung komplett über die GUI

- **Projekt & Struktur**: Neues Projekt anlegen oder Projektordner per nativem Dialog öffnen (inkl. Schnellzugriff auf das zuletzt geöffnete Projekt); Teile/Akte, Kapitel und Szenen anlegen, umbenennen, sortieren (▲/▼) und löschen; Kapitel-Wortziele und Status verwalten.
- **Schreiben**: Szenen-Editor mit `Strg+S`, Live-Wort-/Zeichenzähler, Fokus-Modus, Hell/Dunkel-Theme und ausklappbarer Szenen-Metadaten-Leiste (Titel, Status, POV, Zeitmarker, Zusammenfassung, anwesende Figuren).
- **Corkboard & Beat-Sheet**: Drei-Akt-Übersicht und klickbare Szenenkarten.
- **Figuren, Glossar & Timeline**: Vollständige Verwaltung inkl. Aliase, Merkmale, Entwicklungsbogen, Beziehungen, Erstauftreten und Szenen-Verknüpfungen.
- **Analyse, Handwerk & Review**: Stilmetriken, Rede-Erkennung, Satzeichen, Wolf-Schneider-Trennprüfung, Wörterbuch-Rechtschreibung, Kontinuitätsbericht mit Sprung zur Szene, OpenThesaurus-Suche (Klick fügt Synonym am Cursor ein) und Review-Queue mit Annehmen/Verwerfen.
- **KI & Prompts**: Streaming-Antworten, Prompt-Bibliothek verwalten, Figuren-/Glossar-Extraktion mit Vorschau & Bestätigung, Ein-Klick-Einstellungen inkl. Routing pro Aufgabe und nativen Datei-Dialogen.
- **Historie, Statistik & Export**: Snapshot-Liste mit farbigem LCS-Diff und Ein-Klick-Wiederherstellung, Tagesziel-Fortschrittsbalken + 7-Tage-Verlauf, Export als EPUB 3 / PDF / Markdown / TXT / Bühnenmanuskript sowie Serien-Kontext-Export.
- **Integrierter Updater**: Automatische (abschaltbare) Prüfung auf neue GitHub-Releases beim Start, Anzeige der Release-Notes, Download mit Fortschrittsbalken und direkter Installer-Start.

## Build & Test

```bash
cargo test                             # alle Workspace-Crates (ohne Tauri-App)
cargo test -p autorenwerkstatt-app     # inkl. Tauri-App & Updater-Tests
cargo build -p autorenwerkstatt-app    # Tauri-App (Linux: webkit2gtk, macOS: Xcode-CLT, Windows: MSVC + WebView2)
cd app/frontend && npm install && npm run build
```

Die Tauri-App liegt bewusst nicht in `default-members`, damit `cargo test` auf
jeder Maschine ohne Desktop-Abhängigkeiten läuft.

## Lokale KI aktivieren

```bash
cargo build -p autorenwerkstatt-app --features local-llama
```

Braucht C/C++-Toolchain und libclang (bindgen); GPU-Layer optional über die
Einstellungen, CPU-Pfad ist Default. Das Modell wird über die Einstellungen
(„Modell jetzt laden“ oder „Ein-Klick übernehmen“) automatisch nach
`~/.config/autorenwerkstatt/models` (Windows: `%APPDATA%\autorenwerkstatt\models`) geladen.

## ToDo & Vorschläge

Ideen für kommende Versionen:

- [ ] **Auto-Save & Crash-Recovery**: Automatisches Speichern alle 30 Sekunden (konfigurierbar) und Wiederherstellung ungesicherter Änderungen nach Absturz.
- [ ] **Projektweite Suche & Ersetzen**: Volltextsuche (inkl. Regex und Groß-/Kleinschreibung) über alle Szenen, Figuren und Glossareinträge.
- [ ] **Inline-Markierungen im Editor**: Satzeichen-, Stil- und Rechtschreibbefunde direkt im Text unterstreichen und per Klick/Kontextmenü korrigieren.
- [ ] **Drag & Drop**: Szenen, Kapitel und Corkboard-Karten per Drag & Drop umsortieren und zwischen Kapiteln verschieben.
- [ ] **Import-Assistent**: Bestehende Manuskripte aus `.docx`, `.md`, `.txt` oder Scrivener-Projekten direkt über die GUI importieren und automatisch in Kapitel/Szenen aufteilen.
- [ ] **Ein-Klick-Ressourcen-Download**: Deutsches Standard-Wörterbuch, OpenThesaurus-Datenbank und nlprule-Binärdateien direkt aus den Einstellungen herunterladen (analog zum lokalen KI-Modell).
- [ ] **Formatierungs-Toolbar & Split-Editor**: Markdown-Schnellformatierung (kursiv, fett, deutsche Anführungszeichen `„…“` automatisch), Schreibmaschinen-Modus (Cursor zentriert) und Split-View zum Parallel-Lesen zweier Szenen.
- [ ] **Erweiterter Buchsatz-Export**: Typografie-Optionen für PDF/EPUB (Schriftart, Seitenformat A5/Taschenbuch, Kopf-/Fußzeilen, Inhaltsverzeichnis, Buchcover-Bild).
- [ ] **Plattform-Builds & Signierung**: GitHub-Actions-Release-Matrix um macOS (`.dmg`) und Linux (`.AppImage`/`.deb`) erweitern; optional signierte Delta-Updates über `tauri-plugin-updater` + `TAURI_SIGNING_PRIVATE_KEY`.
- [ ] **Projekt-Backup & Git-Integration**: Ein-Klick-ZIP-Backup und optionale Git-Commit-/Synchronisations-Bedienung direkt in der GUI.
