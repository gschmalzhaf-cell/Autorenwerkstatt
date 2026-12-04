# Gideon's Autorenwerkstatt

Schreibprogramm für Romane und Theaterstücke in Rust: strukturierte Kapitel- und
Szenenverwaltung, Figurenprofile, Glossar, Rechtschreib-/Grammatikprüfung,
Thesaurus, Rede- und Satzeichenerkennung, Kontinuitäts- und Stilanalyse,
Export in EPUB/PDF/Manuskriptformate. KI-Aufgaben laufen wahlweise über die
Mistral-API oder ein lokal eingebettetes Modell (llama.cpp, im Prozess – kein
Ollama nötig).

## Aufbau

```text
crates/
  core/         Datenmodell: Werk, Teil/Akt, Kapitel, Szene, Figur, Glossar, Timeline
  storage/      Ordnerbasiertes Projektformat (work.json + scenes/*.md), Snapshots
  editor/       Textbuffer, Edits, Satz-/Wortzählung
  analysis/     Stilmetriken, Rede-Erkennung (Anführungszeichen), Satzeichen-Regeln
  ai/           LlmProvider-Trait, MistralClient (SSE-Streaming, JSON-Schema), Routing
  continuity/   Kontinuitätsprüfungen (POV, Aliase, Glossar, Timeline, Erstauftreten)
  export/       Markdown, Plain Text, Bühnenmanuskript (EPUB/PDF in Phase 5)
app/            Tauri 2: Rust-Commands + Web-Frontend (Vanilla/Vite)
```

## Projektformat

```text
<projekt>/
  work.json                  # Werk-Metadaten (Szenentexte ausgelassen), Formatversion 1
  scenes/<scene_id>.json     # Szenen-Metadaten
  scenes/<scene_id>.md       # Szenentext (Markdown, menschenlesbar & git-kompatibel)
  snapshots/<scene_id>/…md   # Text-Snapshots (neueste 50 je Szene)
```

## Build & Test

```bash
cargo test                 # alle Crates (ohne Tauri-App)
cargo build -p autorenwerkstatt-app   # Tauri-App, braucht System-Webview
                                       # (Linux: webkit2gtk, macOS: Xcode-CLT, Windows: MSVC + WebView2)
cd app/frontend && npm install && npm run dev   # Frontend allein (Vite)
```

Die Tauri-App liegt bewusst nicht in `default-members`, damit `cargo test` auf
jeder Maschine ohne Desktop-Abhängigkeiten läuft.

## Roadmap

1. **Fundament** – Datenmodell, Speicherung, Tauri-Grundgerüst ✅ (dieser Stand: Crates + App-Scaffold)
2. **KI-Adern** – LlmProvider ✅ (Trait + MistralClient + Routing), LocalLlama (llama-cpp-2) als Nächstes
3. **Gedächtnis** – Figuren-/Glossar-Extraktion per JSON-Schema
4. **Handwerk** – nlprule + Wörterbuch + Thesaurus + Stil-Analyse ✅ (erste Stufe)
5. **Feinschliff** – Review-Queue für Rede/Satzeichen, Perspektiven-Tracker, Corkboard
6. **Veröffentlichung** – EPUB/PDF-Export, Statistik, Prompt-Bibliothek, Diff

## KI-Routing

Jede Aufgabe (`Task`) hat einen bevorzugten Provider; fällt dieser aus, greift
die Fallback-Kette. Satzeichen-/Rede-Vorschläge und NER laufen lokal,
stilistisches Lektorat und strukturierte Extraktion bevorzugt über Mistral.
