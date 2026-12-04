# Changelog

Alle nennenswerten Änderungen an diesem Projekt werden hier dokumentiert.
Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/),
die Versionierung [Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

### Hinzugefügt
- **Zentrale Einstellungen in der App** („Ein-Klick übernehmen“): Mistral-API-Key und Modell, lokale KI inkl. GGUF-Pfad, Auto-Download mit Fortschrittsbalken, GPU-Layer, Routing-Vorgaben, Wörterbuch-/Thesaurus-/nlprule-Pfade, tägliches Wortziel, Dark Mode, Fokus-Modus – persistiert in `settings.json` im App-Konfig-Verzeichnis und sofort aktiv.
- **Dark Mode / Fokus-Modus** als Umschalter im Frontend.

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
- Updater-Plugin noch nicht aktiv (braucht eigenen Signier-Key via `TAURI_SIGNING_PRIVATE_KEY`).
- PDF-Export ist ein minimaler Writer (Helvetica, kein komplexes Satz-Layout).
- CI baut zunächst nur Windows (MSI + NSIS); macOS/Linux folgen.

[0.1.0]: https://github.com/gschmalzhaf-cell/Autorenwerkstatt/releases/tag/app-v0.1.0
