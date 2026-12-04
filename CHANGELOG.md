# Changelog

Alle nennenswerten Änderungen an diesem Projekt werden hier dokumentiert.
Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/),
die Versionierung [Semantic Versioning](https://semver.org/lang/de/).

## [0.2.0] – 2026-12-04

Vollständige GUI-Abdeckung, Code-Optimierungen, Fehlerbehebungen und integrierter Updater.

### Hinzugefügt
- **Integrierter GitHub-Releases-Updater**: Automatische Update-Prüfung beim App-Start (in den Einstellungen abschaltbar), Update-Dialog mit Release-Notes, SemVer-Vergleich, Download mit Fortschrittsbalken und direktem Start des Windows/macOS/Linux-Installers.
- **Vollständige GUI-Bedienung ohne Ausnahme**:
  - **Projektverwaltung**: Neues Projekt anlegen (inkl. Start-Struktur Teil/Kapitel/Szene), Projektordner per nativem System-Dialog öffnen, Schnellzugriff auf das zuletzt geöffnete Projekt, Werk-Titel und -Typ (Roman/Theaterstück) bearbeiten.
  - **Strukturbaum-CRUD**: Teile/Akte, Kapitel (inkl. Wortziel & Status) und Szenen direkt im Baum anlegen, umbenennen, umsortieren (▲/▼) und löschen.
  - **Szenen-Metadaten**: Titel, Status, POV-Figur, Zeitmarker, Zusammenfassung und anwesende Figuren direkt in der ausklappbaren Editor-Leiste bearbeiten; Tastenkürzel `Strg+S` zum Speichern.
  - **Corkboard & Drei-Akt-Beat-Sheet**: Visuelle Szenenkarten mit Klick-Sprung in den Editor.
  - **Figuren-, Glossar- & Timeline-Verwaltung**: Vollständiges Anlegen, Bearbeiten und Löschen inkl. Aliasen, Merkmalen, Entwicklungsbogen, Beziehungen, Erstauftreten und Szenen-Verknüpfungen.
  - **Kontext-Panel mit 5 Tabs**: Analyse (Stil, Rede, Satzeichen, Rechtschreibung, Wolf-Schneider-Trennprüfung, klickbare Kontinuitätsbefunde), Review-Queue (inkl. „Erledigte leeren“), KI & Prompt-Bibliothek (Streaming, Prompt-Editor, Figuren-/Glossar-Extraktion mit Vorschau & Bestätigung), OpenThesaurus (Klick fügt Synonym am Cursor ein) und Versionshistorie (Snapshot-Liste, farbiger LCS-Diff, Wiederherstellen).
  - **Statistik & Export**: Tagesziel-Fortschrittsbalken, 7-Tage-Verlauf, Live-Textvorschau, nativer Speichern-Dialog für EPUB 3 / PDF / Markdown / TXT / Bühnenmanuskript sowie Serien-Kontext-Export (kopieren & speichern).
  - **Zentrale Einstellungen**: KI-Routing je Aufgabe, native Datei-Auswahl-Buttons für GGUF/Wörterbuch/Thesaurus/nlprule, Modell-Download-Button, Dark Mode, Fokus-Modus und Auto-Update-Option.
- **ToDo & Vorschläge** in `README.md` ergänzt.

### Verbessert & Optimiert
- **Backend-Stabilität**: Alle `Mutex::lock().unwrap()`-Aufrufe im Tauri-Backend durch sichere Fehlerbehandlung ersetzt; KI-Router wird beim App-Start automatisch aus `settings.json` initialisiert.
- **Storage-Performance**: `open_project` von $O(N^2)$ auf $O(N)$ optimiert; neues `save_work_meta` vermeidet unnötiges Neuschreiben aller Szenen-Dateien; `save_scene` synchronisiert Metadaten in `work.json` und aktualisiert automatisch die Tagesstatistik inkl. Tagesziel.
- **Kontinuitäts-Performance**: `check_alias_collisions` von $O(N^2)$ auf $O(N)$ (`HashMap`) optimiert.
- **TypeScript**: Strikte `tsconfig.json` für das Frontend ergänzt.

### Behoben
- **Kritischer UTF-8-Panic in `analysis::punctuation::check`**: Texte, die leer sind oder mit Mehrbyte-Zeichen beginnen (z. B. deutsche Anführungszeichen `„` oder Umlaute), führten beim Prüfen doppelter Leerzeichen zum Absturz.
- **Komma-Vorschlag in `analysis::punctuation::check`**: Ersetzungs-Span und Vorschlagstext korrigiert (verhindert Text-Duplikation beim Annehmen über die Review-Queue).
- **Rechtschreibprüfung (`analysis::spelling`)**: Eigennamen mitten im Satz werden nach Leerzeichen nicht mehr fälschlich als Satzanfang geprüft; Längen-Vorfilter nutzt nun Zeichen- statt Byte-Anzahl.

## [0.1.0] – 2026-12-04

Erster öffentlicher Release (Windows, MSI + NSIS-Installer).

### Hinzugefügt
- **Werkstruktur**: Romane und Theaterstücke mit Teilen/Akten, Kapiteln und Szenen; Status je Szene (Entwurf/Überarbeitet/Fertig), Wortziel je Kapitel, automatische Nummerierung.
- **Projektformat**: menschenlesbares, Git-kompatibles Ordnerformat (`work.json` + `scenes/*.md`) mit Versions-Snapshots je Szene (neueste 50).
- **KI-Schicht**: `LlmProvider`-Trait mit `MistralClient` (SSE-Streaming, strukturierte JSON-Ausgaben per `response_format: json_schema`) und `LocalLlama` (llama-cpp-2 im Prozess, Feature `local-llama`, Lazy-Load, Auto-Download eines deutschen GGUF-Modells von Hugging Face mit Fortschrittsanzeige, Quantisierung nach verfügbarem RAM). Task-Routing mit Fallback-Kette; Satzeichen/Rede lokal, Lektorat/Extraktion bevorzugt über Mistral.
- **Extraktions-Pipeline**: semi-automatische Figurenprofile und Glossar per JSON-Schema; fuzzy Merge mit Änderungsprotokoll, nie automatische Änderungen ohne Bestätigung (Review-Queue-Prinzip).
- **Handwerk**: Wörterbuch-Rechtschreibung mit Edit-Distanz-Vorschlägen, OpenThesaurus-Panel mit Register-Filter, Stil-Analyse (Satzlängen-Rhythmus, Füllwörter, Adjektiv-Dichte, wiederholte Satzanfänge), Rede-Erkennung über Anführungszeichen, naive Satzeichen-Regeln; Grammatik über nlprule hinter Feature `nlprule-grammar`.
- **Kontinuität**: POV-Prüfung und Perspektiven-Tracker, Alias-Kollisionen, Glossar-/Timeline-Referenzen, Timeline-Konsistenz (Tag-/Tageszeit-Reihenfolge), Erstauftreten-Prüfung, Serien-Kontext-Export für Folgebände.
- **Review-Queue**: Satzeichen- und Rede-Vorschläge mit Annehmen/Verwerfen; Snapshot vor jeder angenommenen Änderung.
- **Corkboard**: Szenen-Karten (Titel, Zusammenfassung, Status, POV, Anwesende, Wortzahl) und Drei-Akt-Beat-Sheet.
- **Export**: EPUB 3, PDF (eingebauter Writer), Bühnenmanuskript (deutscher Standard), Markdown, Plain Text; Trenn-Prüfliste (Wolf-Schneider-Auszug).
- **Werkstatt**: Schreibstatistik mit Tagesziel, Prompt-Bibliothek mit Platzhaltern, LCS-Diff für Snapshot-Vergleiche.
- **App**: Tauri 2 mit Web-Frontend (Strukturbaum, Editor, Kontext-Panel), Dark-Mode-fähiges Layout.

### Bekannte Einschränkungen
- Lokale KI (`local-llama`) und nlprule-Grammatik sind Cargo-Features und im Standard-Release nicht einkompiliert; CPU-Pfad, GPU optional.
- PDF-Export ist ein minimaler Writer (Helvetica, kein komplexes Satz-Layout).
- CI baut zunächst nur Windows (MSI + NSIS); macOS/Linux folgen.

[0.2.0]: https://github.com/gschmalzhaf-cell/Autorenwerkstatt/releases/tag/app-v0.2.0
[0.1.0]: https://github.com/gschmalzhaf-cell/Autorenwerkstatt/releases/tag/app-v0.1.0
