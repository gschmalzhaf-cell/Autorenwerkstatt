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

1. **Fundament** – Datenmodell, Speicherung, Tauri-Grundgerüst ✅
2. **KI-Adern** ✅ – `LlmProvider`-Trait, `MistralClient` (SSE + JSON-Schema), Task-Routing mit Fallback, `LocalLlama` (llama-cpp-2, Feature `local-llama`) mit Lazy-Load, Auto-Download (LeoLM GGUF von Hugging Face, Quantisierung nach RAM) und Fortschritts-Callback; Tauri-Commands `configure_ai` / `ensure_local_model` / `ai_complete` (Streaming per `Channel`)
3. **Gedächtnis** ✅ – Figuren-/Glossar-Extraktion per JSON-Schema (`ai::extract`), Apply mit Änderungsprotokoll, fuzzy Merge, Serien-Kontext-Export (`continuity::series_context_export`); Tauri-Commands `extract_scene_entities` / `apply_extracted_entities` / `series_context`
4. **Handwerk** ✅ – Wörterbuch-Rechtschreibung mit Edit-Distanz-Vorschlägen (`analysis::spelling`), OpenThesaurus-Panel (`analysis::thesaurus`, Register-Filter), Stil-Analyse, naive Satzeichen-Regeln; Grammatik über nlprule hinter Feature `nlprule-grammar` (Binärdaten zur Laufzeit laden); Tauri-Commands `spellcheck_text` / `thesaurus_lookup`
5. **Feinschliff** ✅ – Review-Queue (`core::review`, `review.json`, Annehmen/Verwerfen mit Snapshot, `editor::apply_suggestion`), Perspektiven-Tracker (`check_pov_switches`), Timeline-Konsistenz (`check_timeline_consistency`: Tag-/Tageszeit-Reihenfolge), Corkboard (`scene_cards`) + Drei-Akt-Beat-Sheet; Tauri-Commands `enqueue_scene_review` / `review_queue` / `resolve_suggestion` / `scene_cards` / `beat_sheet`
6. **Veröffentlichung** ✅ – EPUB 3 als echtes ZIP (`export::epub`), minimaler PDF-Writer (`export::pdf`, Helvetica/WinAnsi, keine externen Libs), Trenn-Prüfliste Wolf-Schneider (`export::separation`), Schreibstatistik (`storage::stats`, `stats.json` + Tagesziel), Prompt-Bibliothek mit Platzhaltern (`storage::prompts`), LCS-Zeilen-Diff für Snapshots (`editor::diff`); Tauri-Commands `export_to_file` / `check_separations` / `record_stats` / `list_prompts` / `render_prompt` / `diff_snapshots`

## Lokale KI aktivieren

```bash
cargo build -p autorenwerkstatt-app --features local-llama
```

Braucht C/C++-Toolchain und libclang (bindgen); GPU-Layer optional über
`LocalLlama::with_gpu_layers`, CPU-Pfad ist Default. Das Modell wird beim
ersten `ensure_local_model` automatisch nach `~/.config/autorenwerkstatt/models`
(Windows: `%APPDATA%\autorenwerkstatt\models`) geladen.

## KI-Routing

Jede Aufgabe (`Task`) hat einen bevorzugten Provider; fällt dieser aus, greift
die Fallback-Kette. Satzeichen-/Rede-Vorschläge und NER laufen lokal,
stilistisches Lektorat und strukturierte Extraktion bevorzugt über Mistral.
