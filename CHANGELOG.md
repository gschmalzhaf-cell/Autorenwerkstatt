# Changelog

Alle nennenswerten Änderungen an diesem Projekt werden hier dokumentiert.
Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/),
die Versionierung [Semantic Versioning](https://semver.org/lang/de/).

## [0.4.0] – 2026-12-04

Automatische Erkennung von Figuren, Glossar & Timeline (ohne KI-Zwang, neben der manuellen Pflege), automatischer Struktur-Berater und automatische Einbettung des Changelogs in GitHub-Releases.

### Hinzugefügt
- **Automatische Figurenerkennung (`✨ Automatisch erkennen`)**: Erkennt Figuren im gesamten Werk lokal (ohne API-Key) über Bühnen-Sprecherzeilen, Redebegleitsätze, Anreden/Titel und wiederkehrende Eigennamen inkl. Fundstellen-Anzahl, Erstauftreten und Kontext-Vorschau. Bestehende manuelle Profile bleiben unberührt; Szenen-Anwesenheiten werden automatisch ergänzt.
- **Automatisches Glossar (`✨ Automatisch erkennen`)**: Erkennt wiederkehrende Welt-/Fachbegriffe, Komposita und kursiv markierte Begriffe inkl. automatisch abgeleiteter Definition und Szenen-Vorkommen – mit Vorschau & Auswahl, ohne manuelle Glossareinträge zu überschreiben.
- **Automatische Timeline (`✨ Automatisch erstellen`)**: Extrahiert Zeitmarker, Tageszeiten, Wochentage, Jahreszahlen und relative Zeitübergänge (z. B. „Am nächsten Morgen“, „Drei Tage später“) aus allen Szenen und erzeugt eine chronologische Timeline-Vorschau, ohne manuelle Ereignisse zu duplizieren oder zu überschreiben.
- **Ein-Klick Auto-Welt-Scan**: Führt Figuren-, Glossar- und Timeline-Erkennung gebündelt im Analyse-Panel aus.
- **Automatische Strukturverbesserungen (`🧭 Struktur-Vorschläge`)**: Analysiert Drei-Akt-Balance (Wortverteilung Akt 1/2/3), Kapitel- und Szenen-Pacing, Wortziel-Abweichungen, Dialog- vs. Erzählanteil, Figuren-Präsenzlücken und fehlende Metadaten – mit konkreten Handlungsempfehlungen und Klick-Sprung direkt in die betroffene Szene (verfügbar im Analyse-Panel und im Corkboard).
- **CHANGELOG direkt im GitHub Release**: Der Release-Workflow extrahiert den jeweiligen Versions-Abschnitt automatisch aus `CHANGELOG.md` und schreibt ihn dauerhaft in die GitHub-Release-Beschreibung (auch sichtbar im integrierten In-App-Updater).

## [0.3.0] – 2026-12-04

Alle 10 Roadmap-ToDos & Vorschläge umgesetzt: Auto-Save & Crash-Recovery, projektweite Suche & Ersetzen, Inline-Markierungen, Drag & Drop, Manuskript-Import, Ein-Klick-Ressourcen-Download, Formatierungs-Toolbar & Split-View, Buchsatz-Export, Multi-Plattform-Builds sowie ZIP-Backup & Git-Integration.

### Hinzugefügt
- **Auto-Save & Crash-Recovery**: Konfigurierbares Auto-Save-Intervall (Standard: 30 s) in den Einstellungen, automatische Entwurfssicherung unter `recovery/` und automatischer Wiederherstellungs-Dialog beim Öffnen des Projekts.
- **Projektweite Suche & Ersetzen (`Strg+Umschalt+F`)**: Volltextsuche (Literal & Regex, Groß-/Kleinschreibung) über alle Szenen, Figuren und Glossareinträge mit Klick-Sprung zur Fundstelle sowie Ersetzen in aktueller Szene oder im gesamten Projekt (mit automatischem Snapshot vor jeder Änderung).
- **Inline-Markierungen im Editor**: Synchronisierte Text-Markierungen für Satzeichen, Füllwörter und Rechtschreibung inkl. klickbarer Korrektur-Leiste direkt über dem Editor.
- **Drag & Drop**: Szenen und Kapitel im Strukturbaum sowie Szenenkarten im Corkboard per Drag & Drop umsortieren und zwischen Kapiteln/Teilen verschieben.
- **Manuskript-Import-Assistent**: Bestehende `.docx`-, `.md`- und `.txt`-Dateien über die GUI importieren und automatisch in Kapitel und Szenen aufteilen.
- **Ein-Klick-Ressourcen-Download**: Deutsches Wörterbuch, OpenThesaurus (inkl. ZIP-Entpackung und Unterstützung des nativen `;`-Synset-Formats) sowie nlprule Rules & Tokenizer (inkl. Gzip-Entpackung) direkt aus den Einstellungen herunterladen und automatisch aktivieren.
- **Formatierungs-Toolbar, Smart Quotes, Schreibmaschinen-Modus & Split-View**: Schnellformatierung (`**Fett**`, `*Kursiv*`, Überschrift, `„…“`, `* * *`), automatische deutsche Anführungszeichen beim Tippen, zentrierter Schreibmaschinen-Modus und Split-View zum Parallel-Lesen einer zweiten Szene.
- **Erweiterter Buchsatz-Export**: PDF mit Seitenformaten (A4, A5, Taschenbuch 125×190 mm), Schriftarten (Helvetica, Times-Roman, Courier), Schriftgröße, Kopf-/Fußzeile mit Seitenzahlen und Inhaltsverzeichnis; EPUB 3 mit Autor-Metadaten und optionalem Cover-Bild (`.png`/`.jpg`/`.webp`).
- **Plattform-Builds & Signierung**: GitHub-Actions-Release-Matrix erweitert auf Windows (MSI + NSIS), macOS (`.dmg`) und Linux (`.AppImage`/`.deb`) inkl. optionaler `TAURI_SIGNING_PRIVATE_KEY`-Unterstützung.
- **Projekt-Backup & Git-Integration**: Ein-Klick-ZIP-Backup des gesamten Projekts sowie Git-Status, Init, Commit, Log, Pull & Push direkt in der GUI.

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

[0.4.0]: https://github.com/gschmalzhaf-cell/Autorenwerkstatt/releases/tag/app-v0.4.0
[0.3.0]: https://github.com/gschmalzhaf-cell/Autorenwerkstatt/releases/tag/app-v0.3.0
[0.2.0]: https://github.com/gschmalzhaf-cell/Autorenwerkstatt/releases/tag/app-v0.2.0
[0.1.0]: https://github.com/gschmalzhaf-cell/Autorenwerkstatt/releases/tag/app-v0.1.0
