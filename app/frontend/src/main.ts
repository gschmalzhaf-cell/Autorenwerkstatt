import { invoke, Channel } from "@tauri-apps/api/core";
import "./style.css";
import {
  FeatureContext,
  attachCardDragAndDrop,
  attachTreeDragAndDrop,
  checkAndShowRecoveries,
  configureAutoSave,
  getExportOptions,
  initAutoWorldAndStructureAdvisor,
  initBackupAndGit,
  initEditorEnhancements,
  initImportAndResources,
  initSearchAndReplace,
  refreshGitStatus,
  refreshSplitSceneOptions,
  scheduleInlineDiagnostics,
  scheduleRecoveryDraft,
  setEditorModes,
} from "./features";

// ---------- Typen ----------

interface AppSettings {
  mistral_api_key: string;
  mistral_model: string;
  use_local: boolean;
  local_model_file: string;
  auto_download_model: boolean;
  n_gpu_layers: number;
  routing: Record<string, string>;
  dict_path: string;
  thesaurus_path: string;
  nlprule_rules_path: string;
  nlprule_tokenizer_path: string;
  dark_mode: boolean;
  focus_mode: boolean;
  daily_word_goal: number;
  auto_check_updates: boolean;
  last_project_path: string;
  autosave_interval_secs: number;
  smart_quotes: boolean;
  typewriter_mode: boolean;
  inline_highlights: boolean;
}

interface SceneRef {
  chapter_id: string;
  scene_id: string;
}

interface Scene {
  id: string;
  title: string;
  summary: string;
  status: "draft" | "revised" | "done";
  pov: string | null;
  time_marker: string | null;
  present_characters: string[];
  text: string;
}

interface Chapter {
  id: string;
  title: string;
  number: number;
  word_target: number | null;
  status: "draft" | "revised" | "done";
  scenes: Scene[];
}

interface Part {
  id: string;
  title: string;
  order: number;
  chapters: Chapter[];
}

interface Relation {
  target_id: string;
  kind: string;
  note: string | null;
}

interface Character {
  id: string;
  name: string;
  aliases: string[];
  traits: string[];
  relations: Relation[];
  first_appearance: SceneRef | null;
  arc: string | null;
}

interface GlossaryEntry {
  term: string;
  definition: string;
  occurrences: SceneRef[];
}

interface TimelineEvent {
  id: string;
  title: string;
  time_marker: string;
  description: string | null;
  scene_refs: SceneRef[];
}

interface Work {
  id: string;
  kind: "novel" | "stage";
  title: string;
  parts: Part[];
  characters: Character[];
  glossary: GlossaryEntry[];
  timeline: TimelineEvent[];
}

interface SceneCard {
  scene_id: string;
  chapter_id: string;
  chapter_number: number;
  title: string;
  summary: string;
  status: string;
  pov_name: string | null;
  time_marker: string | null;
  present: string[];
  word_count: number;
}

interface PromptTemplate {
  name: string;
  system: string | null;
  template: string;
}

interface SnapshotInfo {
  index: number;
  filename: string;
  timestamp_secs: number;
  word_count: number;
  preview: string;
}

interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_name: string;
  release_notes: string;
  published_at: string;
  html_url: string;
  download_url: string | null;
  asset_name: string | null;
}

// ---------- App-Zustand ----------

let currentWork: Work | null = null;
let currentScene: Scene | null = null;
let isDirty = false;
let cachedPrompts: PromptTemplate[] = [];
let latestUpdateInfo: UpdateInfo | null = null;
let lastProjectPath = "";
let selectedCharId: string | null = null;
let selectedGlossTerm: string | null = null;
let selectedTimelineId: string | null = null;

// ---------- Hilfsfunktionen ----------

const $ = <T extends HTMLElement = HTMLElement>(id: string) =>
  document.getElementById(id) as T;

function esc(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function toast(msg: string, kind: "info" | "ok" | "warn" | "error" = "info") {
  const container = $("toast-container");
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.textContent = msg;
  container.appendChild(el);
  setTimeout(() => el.remove(), 4200);
}

function openModal(id: string) {
  $(id).classList.remove("hidden");
}
function closeModal(id: string) {
  $(id).classList.add("hidden");
}

function setDirty(dirty: boolean) {
  isDirty = dirty;
  $("dirty-indicator").classList.toggle("hidden", !dirty);
}

function countWords(text: string): number {
  return text.trim().split(/\s+/).filter(Boolean).length;
}

function allSceneRefs(): { ref: SceneRef; label: string }[] {
  if (!currentWork) return [];
  const out: { ref: SceneRef; label: string }[] = [];
  for (const part of currentWork.parts) {
    for (const ch of part.chapters) {
      for (const sc of ch.scenes) {
        out.push({
          ref: { chapter_id: ch.id, scene_id: sc.id },
          label: `Kap. ${ch.number} – ${sc.title || "(ohne Titel)"}`,
        });
      }
    }
  }
  return out;
}

function applyTheme(dark: boolean) {
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}

function applyFocus(focus: boolean) {
  $("app").classList.toggle("focus-mode", focus);
}

function switchView(viewName: string) {
  document.querySelectorAll<HTMLButtonElement>("#main-tabs .tab").forEach((b) => {
    b.classList.toggle("active", b.dataset.view === viewName);
  });
  document.querySelectorAll<HTMLElement>("#main-area .view").forEach((v) => {
    const active = v.id === `view-${viewName}`;
    v.classList.toggle("hidden", !active);
    v.classList.toggle("active", active);
  });
  if (viewName === "corkboard") renderCorkboard();
  if (viewName === "characters") renderCharactersView();
  if (viewName === "world") {
    renderGlossaryView();
    renderTimelineView();
  }
  if (viewName === "publish") {
    refreshStats();
    refreshGitStatus();
  }
}

function switchPanel(panelName: string) {
  document.querySelectorAll<HTMLButtonElement>(".panel-tab").forEach((b) => {
    b.classList.toggle("active", b.dataset.panel === panelName);
  });
  document.querySelectorAll<HTMLElement>(".panel-pane").forEach((p) => {
    const active = p.id === `panel-${panelName}`;
    p.classList.toggle("hidden", !active);
    p.classList.toggle("active", active);
  });
  if (panelName === "review") refreshReviewQueue();
  if (panelName === "ai") refreshAiPanel();
  if (panelName === "history") refreshSnapshots();
}

// ---------- Projekt laden / erstellen ----------

async function openProjectByPath(path: string) {
  if (!path) return;
  try {
    const title = await invoke<string>("open_project", { path });
    document.title = `Autorenwerkstatt – ${title}`;
    lastProjectPath = path;
    currentScene = null;
    setDirty(false);
    await refreshStructure();
    // Erste Szene automatisch laden, falls vorhanden.
    const first = currentWork?.parts[0]?.chapters[0]?.scenes[0];
    if (first) {
      await loadScene(first.id);
    } else {
      $("editor-workspace").classList.add("hidden");
      $("editor-empty").classList.remove("hidden");
    }
    toast(`Projekt „${title}“ geöffnet`, "ok");
    await checkAndShowRecoveries(featureCtx);
  } catch (e) {
    toast(`Projekt konnte nicht geöffnet werden: ${e}`, "error");
  }
}

async function handleOpenProjectDialog() {
  const folder = await invoke<string | null>("pick_folder", {
    title: "Autorenwerkstatt-Projektordner wählen",
  });
  if (folder) {
    await openProjectByPath(folder);
  }
}

async function handleCreateProject() {
  const title = $<HTMLInputElement>("np-title").value.trim();
  const kind = $<HTMLSelectElement>("np-kind").value;
  const path = $<HTMLInputElement>("np-path").value.trim();
  if (!title) return toast("Bitte einen Werktitel eingeben.", "warn");
  if (!path) return toast("Bitte einen Zielordner wählen.", "warn");
  try {
    const createdTitle = await invoke<string>("create_project", { path, kind, title });
    closeModal("new-project-modal");
    document.title = `Autorenwerkstatt – ${createdTitle}`;
    lastProjectPath = path;
    await refreshStructure();
    const first = currentWork?.parts[0]?.chapters[0]?.scenes[0];
    if (first) await loadScene(first.id);
    toast(`Projekt „${createdTitle}“ erstellt`, "ok");
  } catch (e) {
    toast(`Erstellen fehlgeschlagen: ${e}`, "error");
  }
}

// ---------- Strukturbaum ----------

async function refreshStructure() {
  try {
    currentWork = await invoke<Work>("get_structure");
  } catch {
    currentWork = null;
    return;
  }
  const totalWords = currentWork.parts.reduce(
    (a, p) =>
      a + p.chapters.reduce((b, c) => b + c.scenes.reduce((d, s) => d + countWords(s.text || ""), 0), 0),
    0
  );
  const badge = $("work-badge");
  badge.textContent = `${currentWork.title} · ${totalWords.toLocaleString("de-DE")} W.`;
  badge.classList.remove("hidden");
  $("btn-import-manuscript").classList.remove("hidden");
  $("btn-open-search").classList.remove("hidden");
  $("btn-work-meta").classList.remove("hidden");
  $("btn-add-part").classList.remove("hidden");
  refreshSplitSceneOptions(featureCtx);

  const container = $("structure");
  container.innerHTML = "";
  if (currentWork.parts.length === 0) {
    container.innerHTML = `<p class="hint">Noch keine Teile. Klicke oben auf „+ Teil“.</p>`;
    return;
  }

  for (const part of currentWork.parts) {
    const partDiv = document.createElement("div");
    partDiv.className = "tree-part";

    const partRow = document.createElement("div");
    partRow.className = "tree-row tree-part-row";
    partRow.innerHTML = `
      <span class="tree-label">${esc(part.title)}</span>
      <span class="tree-actions">
        <button class="tree-btn" data-act="add-ch" title="Kapitel hinzufügen">+</button>
        <button class="tree-btn" data-act="ren-part" title="Umbenennen">✎</button>
        <button class="tree-btn" data-act="up-part" title="Nach oben">▲</button>
        <button class="tree-btn" data-act="dn-part" title="Nach unten">▼</button>
        <button class="tree-btn del" data-act="del-part" title="Löschen">✕</button>
      </span>
    `;
    attachTreeDragAndDrop(partRow, "part", part.id, "", 0, refreshStructure);
    partRow.querySelectorAll<HTMLButtonElement>(".tree-btn").forEach((btn) => {
      btn.onclick = async (ev) => {
        ev.stopPropagation();
        const act = btn.dataset.act;
        if (act === "add-ch") {
          const t = prompt("Titel des neuen Kapitels:", `Kapitel ${part.chapters.length + 1}`);
          if (t && t.trim()) {
            await invoke("add_chapter", { partId: part.id, title: t.trim(), wordTarget: null });
            await refreshStructure();
          }
        } else if (act === "ren-part") {
          const t = prompt("Neuer Titel für den Teil/Akt:", part.title);
          if (t && t.trim()) {
            await invoke("rename_part", { partId: part.id, title: t.trim() });
            await refreshStructure();
          }
        } else if (act === "up-part" || act === "dn-part") {
          await invoke("move_part", { partId: part.id, direction: act === "up-part" ? -1 : 1 });
          await refreshStructure();
        } else if (act === "del-part") {
          if (confirm(`Teil „${part.title}“ inkl. aller Kapitel und Szenen löschen?`)) {
            await invoke("delete_part", { partId: part.id });
            currentScene = null;
            await refreshStructure();
          }
        }
      };
    });
    partDiv.appendChild(partRow);

    for (let chIdx = 0; chIdx < part.chapters.length; chIdx++) {
      const ch = part.chapters[chIdx];
      const chWords = ch.scenes.reduce((acc, s) => acc + countWords(s.text || ""), 0);
      const targetStr = ch.word_target ? ` / ${ch.word_target}` : "";
      const chRow = document.createElement("div");
      chRow.className = "tree-row tree-ch-row";
      chRow.innerHTML = `
        <span class="status-dot ${ch.status}"></span>
        <span class="tree-label">Kap. ${ch.number}: ${esc(ch.title)}</span>
        <span class="tree-meta">${chWords}${targetStr}</span>
        <span class="tree-actions">
          <button class="tree-btn" data-act="add-sc" title="Szene hinzufügen">+</button>
          <button class="tree-btn" data-act="edit-ch" title="Kapitel bearbeiten">✎</button>
          <button class="tree-btn" data-act="up-ch" title="Nach oben">▲</button>
          <button class="tree-btn" data-act="dn-ch" title="Nach unten">▼</button>
          <button class="tree-btn del" data-act="del-ch" title="Löschen">✕</button>
        </span>
      `;
      attachTreeDragAndDrop(chRow, "chapter", ch.id, part.id, chIdx, refreshStructure);
      chRow.querySelectorAll<HTMLButtonElement>(".tree-btn").forEach((btn) => {
        btn.onclick = async (ev) => {
          ev.stopPropagation();
          const act = btn.dataset.act;
          if (act === "add-sc") {
            const t = prompt("Titel der neuen Szene:", `Szene ${ch.scenes.length + 1}`);
            if (t && t.trim()) {
              const sid = await invoke<string>("add_scene", { chapterId: ch.id, title: t.trim() });
              await refreshStructure();
              await loadScene(sid);
            }
          } else if (act === "edit-ch") {
            $<HTMLInputElement>("cm-id").value = ch.id;
            $<HTMLInputElement>("cm-title").value = ch.title;
            $<HTMLInputElement>("cm-target").value = ch.word_target ? String(ch.word_target) : "";
            $<HTMLSelectElement>("cm-status").value = ch.status;
            openModal("chapter-modal");
          } else if (act === "up-ch" || act === "dn-ch") {
            await invoke("move_chapter", { chapterId: ch.id, direction: act === "up-ch" ? -1 : 1 });
            await refreshStructure();
          } else if (act === "del-ch") {
            if (confirm(`Kapitel „${ch.title}“ inkl. aller Szenen löschen?`)) {
              await invoke("delete_chapter", { chapterId: ch.id });
              await refreshStructure();
            }
          }
        };
      });
      partDiv.appendChild(chRow);

      for (let scIdx = 0; scIdx < ch.scenes.length; scIdx++) {
        const sc = ch.scenes[scIdx];
        const scRow = document.createElement("div");
        scRow.className = `tree-row tree-sc-row${currentScene?.id === sc.id ? " active" : ""}`;
        scRow.innerHTML = `
          <span class="status-dot ${sc.status}"></span>
          <span class="tree-label">${esc(sc.title || "(ohne Titel)")}</span>
          <span class="tree-actions">
            <button class="tree-btn" data-act="up-sc" title="Nach oben">▲</button>
            <button class="tree-btn" data-act="dn-sc" title="Nach unten">▼</button>
            <button class="tree-btn del" data-act="del-sc" title="Löschen">✕</button>
          </span>
        `;
        attachTreeDragAndDrop(scRow, "scene", sc.id, ch.id, scIdx, refreshStructure);
        scRow.onclick = () => {
          switchView("editor");
          loadScene(sc.id);
        };
        scRow.querySelectorAll<HTMLButtonElement>(".tree-btn").forEach((btn) => {
          btn.onclick = async (ev) => {
            ev.stopPropagation();
            const act = btn.dataset.act;
            if (act === "up-sc" || act === "dn-sc") {
              await invoke("move_scene", { sceneId: sc.id, direction: act === "up-sc" ? -1 : 1 });
              await refreshStructure();
            } else if (act === "del-sc") {
              if (confirm(`Szene „${sc.title}“ wirklich löschen?`)) {
                await invoke("delete_scene", { sceneId: sc.id });
                if (currentScene?.id === sc.id) {
                  currentScene = null;
                  $("editor-workspace").classList.add("hidden");
                  $("editor-empty").classList.remove("hidden");
                }
                await refreshStructure();
              }
            }
          };
        });
        partDiv.appendChild(scRow);
      }
    }
    container.appendChild(partDiv);
  }
}

// ---------- Szenen-Editor ----------

function populateSceneMetaControls() {
  if (!currentScene || !currentWork) return;
  $<HTMLInputElement>("scene-title-input").value = currentScene.title;
  $<HTMLSelectElement>("scene-status-select").value = currentScene.status;
  $<HTMLInputElement>("scene-time-input").value = currentScene.time_marker || "";
  $<HTMLInputElement>("scene-summary-input").value = currentScene.summary || "";

  const povSel = $<HTMLSelectElement>("scene-pov-select");
  povSel.innerHTML = `<option value="">— Keine —</option>`;
  for (const c of currentWork.characters) {
    const opt = document.createElement("option");
    opt.value = c.id;
    opt.textContent = c.name;
    povSel.appendChild(opt);
  }
  povSel.value = currentScene.pov || "";

  const presentBox = $("scene-present-list");
  presentBox.innerHTML = "";
  if (currentWork.characters.length === 0) {
    presentBox.innerHTML = `<span class="hint">Lege zuerst Figuren im Tab „Figuren“ an.</span>`;
  } else {
    for (const c of currentWork.characters) {
      const chip = document.createElement("button");
      chip.type = "button";
      const active = currentScene.present_characters.includes(c.id);
      chip.className = `chip-toggle${active ? " selected" : ""}`;
      chip.textContent = c.name;
      chip.onclick = () => {
        if (!currentScene) return;
        const idx = currentScene.present_characters.indexOf(c.id);
        if (idx >= 0) currentScene.present_characters.splice(idx, 1);
        else currentScene.present_characters.push(c.id);
        chip.classList.toggle("selected");
        setDirty(true);
      };
      presentBox.appendChild(chip);
    }
  }
}

async function loadScene(sceneId: string) {
  if (isDirty && currentScene && currentScene.id !== sceneId) {
    await saveCurrentScene(true);
  }
  try {
    currentScene = await invoke<Scene>("get_scene", { sceneId });
    $("editor-empty").classList.add("hidden");
    $("editor-workspace").classList.remove("hidden");
    $<HTMLTextAreaElement>("editor").value = currentScene.text;
    populateSceneMetaControls();
    updateEditorCounters();
    setDirty(false);
    await refreshStructure();
    refreshSnapshots();
    scheduleInlineDiagnostics(featureCtx);
  } catch (e) {
    toast(`Szene konnte nicht geladen werden: ${e}`, "error");
  }
}

function updateEditorCounters() {
  const text = $<HTMLTextAreaElement>("editor").value;
  const words = countWords(text);
  const chars = text.length;
  $("word-count").textContent = `${words.toLocaleString("de-DE")} Wörter · ${chars.toLocaleString("de-DE")} Z.`;
}

async function saveCurrentScene(silent = false) {
  if (!currentScene) return;
  currentScene.title = $<HTMLInputElement>("scene-title-input").value.trim() || "(ohne Titel)";
  currentScene.status = $<HTMLSelectElement>("scene-status-select").value as Scene["status"];
  currentScene.pov = $<HTMLSelectElement>("scene-pov-select").value || null;
  currentScene.time_marker = $<HTMLInputElement>("scene-time-input").value.trim() || null;
  currentScene.summary = $<HTMLInputElement>("scene-summary-input").value.trim();
  currentScene.text = $<HTMLTextAreaElement>("editor").value;
  try {
    const count = await invoke<number>("save_scene", { scene: currentScene });
    setDirty(false);
    $("word-count").textContent = `${count.toLocaleString("de-DE")} Wörter`;
    await refreshStructure();
    if (!silent) toast("Szene gespeichert", "ok");
  } catch (e) {
    toast(`Speichern fehlgeschlagen: ${e}`, "error");
  }
}

function insertAtEditorCursor(snippet: string) {
  const ta = $<HTMLTextAreaElement>("editor");
  if (!currentScene) return toast("Keine Szene geöffnet.", "warn");
  const start = ta.selectionStart ?? ta.value.length;
  const end = ta.selectionEnd ?? ta.value.length;
  ta.value = ta.value.slice(0, start) + snippet + ta.value.slice(end);
  ta.selectionStart = ta.selectionEnd = start + snippet.length;
  ta.focus();
  updateEditorCounters();
  setDirty(true);
}

// ---------- Corkboard & Beat-Sheet ----------

async function renderCorkboard() {
  if (!currentWork) return;
  const beatBox = $("beat-sheet-container");
  const grid = $("corkboard-grid");
  try {
    const beats = await invoke<[string, number, string[]][]>("beat_sheet");
    beatBox.innerHTML = beats
      .map(
        ([name, count, chapters]) => `
        <div class="beat-col">
          <h3>${esc(name)} (${count})</h3>
          <ul>${chapters.map((c) => `<li>${esc(c)}</li>`).join("") || "<li>Noch keine Kapitel</li>"}</ul>
        </div>`
      )
      .join("");

    const cards = await invoke<SceneCard[]>("scene_cards");
    grid.innerHTML = "";
    if (cards.length === 0) {
      grid.innerHTML = `<p class="hint">Keine Szenen vorhanden.</p>`;
      return;
    }
    const chapterCounters = new Map<string, number>();
    for (const card of cards) {
      const idxInChapter = chapterCounters.get(card.chapter_id) ?? 0;
      chapterCounters.set(card.chapter_id, idxInChapter + 1);
      const el = document.createElement("div");
      el.className = `scene-card status-${card.status}`;
      el.innerHTML = `
        <div class="scene-card-head">
          <span>Kap. ${card.chapter_number}</span>
          <span>${card.word_count} W.</span>
        </div>
        <div class="scene-card-title">${esc(card.title || "(ohne Titel)")}</div>
        <div class="scene-card-summary">${esc(card.summary || "Keine Zusammenfassung")}</div>
        <div class="scene-card-foot">
          ${card.pov_name ? `<span class="badge">POV: ${esc(card.pov_name)}</span>` : ""}
          ${card.time_marker ? `<span class="badge">⏱ ${esc(card.time_marker)}</span>` : ""}
          ${card.present.length ? `<span class="badge">👥 ${esc(card.present.join(", "))}</span>` : ""}
        </div>
      `;
      attachCardDragAndDrop(el, card.scene_id, card.chapter_id, idxInChapter, async () => {
        await refreshStructure();
        await renderCorkboard();
      });
      el.onclick = () => {
        switchView("editor");
        loadScene(card.scene_id);
      };
      grid.appendChild(el);
    }
  } catch (e) {
    toast(`Corkboard-Fehler: ${e}`, "error");
  }
}

// ---------- Figuren CRUD ----------

function renderRelationRow(rel: Relation) {
  const row = document.createElement("div");
  row.className = "relation-row";
  const opts = (currentWork?.characters || [])
    .filter((c) => c.id !== selectedCharId)
    .map(
      (c) =>
        `<option value="${esc(c.id)}"${c.id === rel.target_id ? " selected" : ""}>${esc(c.name)}</option>`
    )
    .join("");
  row.innerHTML = `
    <select class="rel-target">${opts}</select>
    <input class="rel-kind" placeholder="Art (z. B. Schwester)" value="${esc(rel.kind)}" />
    <input class="rel-note" placeholder="Notiz" value="${esc(rel.note || "")}" />
    <button type="button" class="btn tiny danger">✕</button>
  `;
  row.querySelector("button")!.onclick = () => row.remove();
  $("char-relations-list").appendChild(row);
}

function loadCharacterIntoForm(c: Character | null) {
  selectedCharId = c?.id || null;
  $<HTMLInputElement>("char-id").value = c?.id || "";
  $<HTMLInputElement>("char-name").value = c?.name || "";
  $<HTMLInputElement>("char-aliases").value = c?.aliases.join(", ") || "";
  $<HTMLInputElement>("char-traits").value = c?.traits.join(", ") || "";
  $<HTMLTextAreaElement>("char-arc").value = c?.arc || "";

  const firstSel = $<HTMLSelectElement>("char-first-app");
  firstSel.innerHTML = `<option value="">— Nicht festgelegt —</option>`;
  for (const item of allSceneRefs()) {
    const val = `${item.ref.chapter_id}::${item.ref.scene_id}`;
    const opt = document.createElement("option");
    opt.value = val;
    opt.textContent = item.label;
    firstSel.appendChild(opt);
  }
  firstSel.value = c?.first_appearance
    ? `${c.first_appearance.chapter_id}::${c.first_appearance.scene_id}`
    : "";

  const relBox = $("char-relations-list");
  relBox.innerHTML = "";
  for (const r of c?.relations || []) renderRelationRow(r);

  $("btn-delete-character").classList.toggle("hidden", !c);
}

function renderCharactersView() {
  const list = $("character-list");
  list.innerHTML = "";
  if (!currentWork || currentWork.characters.length === 0) {
    list.innerHTML = `<p class="hint" style="padding:0.5rem">Noch keine Figuren.</p>`;
    loadCharacterIntoForm(null);
    return;
  }
  for (const c of currentWork.characters) {
    const item = document.createElement("div");
    item.className = `list-item${selectedCharId === c.id ? " active" : ""}`;
    item.innerHTML = `
      <div class="list-item-title">${esc(c.name)}</div>
      <div class="list-item-sub">${esc(c.aliases.join(", ") || c.traits.slice(0, 3).join(", ") || "Figur")}</div>
    `;
    item.onclick = () => {
      loadCharacterIntoForm(c);
      renderCharactersView();
    };
    list.appendChild(item);
  }
  if (selectedCharId) {
    const found = currentWork.characters.find((c) => c.id === selectedCharId) || null;
    loadCharacterIntoForm(found);
  }
}

// ---------- Glossar & Timeline CRUD ----------

function loadGlossaryIntoForm(g: GlossaryEntry | null) {
  selectedGlossTerm = g?.term || null;
  $<HTMLInputElement>("gloss-orig-term").value = g?.term || "";
  $<HTMLInputElement>("gloss-term").value = g?.term || "";
  $<HTMLTextAreaElement>("gloss-def").value = g?.definition || "";
  $("btn-delete-glossary").classList.toggle("hidden", !g);
}

function renderGlossaryView() {
  const list = $("glossary-list");
  list.innerHTML = "";
  if (!currentWork || currentWork.glossary.length === 0) {
    list.innerHTML = `<p class="hint" style="padding:0.5rem">Noch keine Glossar-Einträge.</p>`;
    loadGlossaryIntoForm(null);
    return;
  }
  for (const g of currentWork.glossary) {
    const item = document.createElement("div");
    item.className = `list-item${selectedGlossTerm === g.term ? " active" : ""}`;
    item.innerHTML = `
      <div class="list-item-title">${esc(g.term)}</div>
      <div class="list-item-sub">${esc(g.definition.slice(0, 60))}</div>
    `;
    item.onclick = () => {
      loadGlossaryIntoForm(g);
      renderGlossaryView();
    };
    list.appendChild(item);
  }
}

function loadTimelineIntoForm(ev: TimelineEvent | null) {
  selectedTimelineId = ev?.id || null;
  $<HTMLInputElement>("tl-id").value = ev?.id || "";
  $<HTMLInputElement>("tl-title").value = ev?.title || "";
  $<HTMLInputElement>("tl-marker").value = ev?.time_marker || "";
  $<HTMLTextAreaElement>("tl-desc").value = ev?.description || "";

  const picker = $("tl-scenes-picker");
  picker.innerHTML = "";
  const existing = new Set((ev?.scene_refs || []).map((r) => `${r.chapter_id}::${r.scene_id}`));
  for (const item of allSceneRefs()) {
    const key = `${item.ref.chapter_id}::${item.ref.scene_id}`;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `chip-toggle${existing.has(key) ? " selected" : ""}`;
    btn.dataset.ref = key;
    btn.textContent = item.label;
    btn.onclick = () => btn.classList.toggle("selected");
    picker.appendChild(btn);
  }
  $("btn-delete-timeline").classList.toggle("hidden", !ev);
}

function renderTimelineView() {
  const list = $("timeline-list");
  list.innerHTML = "";
  if (!currentWork || currentWork.timeline.length === 0) {
    list.innerHTML = `<p class="hint" style="padding:0.5rem">Noch keine Timeline-Ereignisse.</p>`;
    loadTimelineIntoForm(null);
    return;
  }
  for (const ev of currentWork.timeline) {
    const item = document.createElement("div");
    item.className = `list-item${selectedTimelineId === ev.id ? " active" : ""}`;
    item.innerHTML = `
      <div class="list-item-title">${esc(ev.title)}</div>
      <div class="list-item-sub">${esc(ev.time_marker)}</div>
    `;
    item.onclick = () => {
      loadTimelineIntoForm(ev);
      renderTimelineView();
    };
    list.appendChild(item);
  }
}

// ---------- Statistik & Export ----------

async function refreshStats() {
  if (!currentWork) return;
  try {
    const data = await invoke<any>("record_stats");
    $("stats-summary").innerHTML = `
      <div class="metric-box"><div class="metric-val">${data.total_words.toLocaleString("de-DE")}</div><div class="metric-lbl">Wörter</div></div>
      <div class="metric-box"><div class="metric-val">${data.scene_count}</div><div class="metric-lbl">Szenen</div></div>
      <div class="metric-box"><div class="metric-val">${data.character_count}</div><div class="metric-lbl">Figuren</div></div>
      <div class="metric-box"><div class="metric-val">${data.glossary_count}</div><div class="metric-lbl">Glossar</div></div>
    `;
    const entries: { day: number; words: number }[] = data.entries || [];
    const todayWords = entries.length ? entries[entries.length - 1].words : data.total_words;
    const prevWords = entries.length >= 2 ? entries[entries.length - 2].words : 0;
    const delta = Math.max(0, todayWords - prevWords);
    const goal = data.daily_goal || 500;
    const pct = Math.min(100, Math.round((delta / Math.max(1, goal)) * 100));
    $("goal-text").textContent = `+${delta.toLocaleString("de-DE")} / ${goal.toLocaleString("de-DE")} Wörter (${pct}%)`;
    $<HTMLDivElement>("goal-bar").style.width = `${pct}%`;

    const last7 = entries.slice(-7);
    const maxW = Math.max(1, ...last7.map((e) => e.words));
    $("stats-chart").innerHTML = last7
      .map((e) => {
        const h = Math.max(6, Math.round((e.words / maxW) * 100));
        const d = new Date(e.day * 86400 * 1000);
        const lbl = `${d.getDate()}.${d.getMonth() + 1}.`;
        return `<div class="chart-col" title="${e.words} Wörter"><div class="chart-bar" style="height:${h}%"></div><span class="chart-lbl">${lbl}</span></div>`;
      })
      .join("");
  } catch (e) {
    toast(`Statistik-Fehler: ${e}`, "error");
  }
}

async function handleExportFile() {
  if (!currentWork) return toast("Kein Projekt geöffnet.", "warn");
  const format = $<HTMLSelectElement>("export-format").value;
  const extMap: Record<string, string> = {
    epub: "epub",
    pdf: "pdf",
    markdown: "md",
    txt: "txt",
    stage: "txt",
  };
  const ext = extMap[format] || "txt";
  const safeTitle = currentWork.title.replace(/[^\p{L}\p{N}_-]+/gu, "_") || "werk";
  const destPath = await invoke<string | null>("pick_save_file", {
    title: "Werk exportieren",
    defaultName: `${safeTitle}.${ext}`,
    extension: ext,
  });
  if (!destPath) return;
  try {
    const bytes = await invoke<number>("export_to_file", {
      format,
      destPath,
      options: getExportOptions(),
    });
    toast(`Exportiert (${bytes.toLocaleString("de-DE")} Bytes) nach ${destPath}`, "ok");
  } catch (e) {
    toast(`Export fehlgeschlagen: ${e}`, "error");
  }
}

async function handleExportPreview() {
  if (!currentWork) return toast("Kein Projekt geöffnet.", "warn");
  const format = $<HTMLSelectElement>("export-format").value;
  const previewFormat = format === "epub" || format === "pdf" ? "markdown" : format;
  try {
    const text = await invoke<string>("export_work", { format: previewFormat });
    const pre = $("export-preview");
    pre.textContent = text;
    pre.classList.remove("hidden");
  } catch (e) {
    toast(`Vorschau fehlgeschlagen: ${e}`, "error");
  }
}

// ---------- Rechtes Panel: Analyse, Review, KI, Thesaurus, Historie ----------

async function runSceneAnalysis() {
  if (!currentScene) return toast("Bitte zuerst eine Szene öffnen.", "warn");
  if (isDirty) await saveCurrentScene(true);
  const out = $("analysis-output");
  try {
    const r = await invoke<any>("analyze_scene", { sceneId: currentScene.id });
    out.innerHTML = `
      <div class="stats-cards" style="grid-template-columns:1fr 1fr">
        <div class="metric-box"><div class="metric-val">${r.style.avg_sentence_len}</div><div class="metric-lbl">Ø Satzlänge</div></div>
        <div class="metric-box"><div class="metric-val">${r.style.adjective_density}%</div><div class="metric-lbl">Adjektiv-Dichte</div></div>
      </div>
      <div class="finding info"><strong>Sätze:</strong> ${r.style.sentence_count} (Streuung ±${r.style.sentence_len_stddev})</div>
      <div class="finding info"><strong>Füllwörter:</strong> ${
        r.style.filler_hits.map((f: any) => `${esc(f[0])} (${f[1]})`).join(", ") || "keine"
      }</div>
      <div class="finding info"><strong>Wiederholte Satzanfänge:</strong> ${
        r.style.repeated_sentence_starts.map((f: any) => `${esc(f[0])} (${f[1]}×)`).join(", ") || "keine"
      }</div>
      <div class="finding info"><strong>Wörtliche Rede:</strong> ${r.dialogue_spans.length} Spannen, ${r.unclosed_quotes.length} ungeschlossen</div>
      ${
        r.punctuation_issues.length
          ? r.punctuation_issues
              .map((i: any) => `<div class="finding warning"><strong>Satzeichen:</strong> ${esc(i.message)}</div>`)
              .join("")
          : `<div class="finding info">Satzeichen: keine Auffälligkeiten.</div>`
      }
      ${
        r.separation_issues.length
          ? r.separation_issues
              .map(
                (i: any) =>
                  `<div class="finding warning"><strong>Trennung (Z. ${i.line_no}):</strong> ${esc(i.message)}</div>`
              )
              .join("")
          : ""
      }
    `;
  } catch (e) {
    out.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
  }
}

async function runSpellcheck() {
  if (!currentScene) return toast("Bitte zuerst eine Szene öffnen.", "warn");
  const out = $("analysis-output");
  try {
    const issues = await invoke<any[]>("spellcheck_text", {
      text: $<HTMLTextAreaElement>("editor").value,
      dictPath: null,
    });
    out.innerHTML =
      `<h3>Rechtschreibung (${issues.length})</h3>` +
      (issues.length
        ? issues
            .map(
              (i) =>
                `<div class="finding warning">${esc(i.message)}${
                  i.suggestions.length ? `<br/><span class="hint">Vorschläge: ${esc(i.suggestions.join(", "))}</span>` : ""
                }</div>`
            )
            .join("")
        : `<div class="finding info">Keine unbekannten Wörter gefunden.</div>`);
  } catch (e) {
    out.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
  }
}

async function runContinuity() {
  if (!currentWork) return toast("Kein Projekt geöffnet.", "warn");
  const out = $("analysis-output");
  try {
    const findings = await invoke<any[]>("continuity_report");
    out.innerHTML = `<h3>Kontinuität (${findings.length})</h3>`;
    if (findings.length === 0) {
      out.innerHTML += `<div class="finding info">Keine Kontinuitäts-Befunde gefunden.</div>`;
      return;
    }
    for (const f of findings) {
      const div = document.createElement("div");
      div.className = `finding ${f.severity}${f.scene_ref ? " clickable" : ""}`;
      div.textContent = f.message;
      if (f.scene_ref) {
        div.title = "Klicken, um zur Szene zu springen";
        div.onclick = () => {
          switchView("editor");
          loadScene(f.scene_ref.scene_id);
        };
      }
      out.appendChild(div);
    }
  } catch (e) {
    out.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
  }
}

async function refreshReviewQueue() {
  if (!currentWork) return;
  const list = $("review-list");
  try {
    const queue = await invoke<any[]>("review_queue");
    list.innerHTML = "";
    if (queue.length === 0) {
      list.innerHTML = `<p class="hint">Review-Queue ist leer.</p>`;
      return;
    }
    for (const item of queue) {
      const card = document.createElement("div");
      card.className = `review-item${item.status !== "pending" ? " resolved" : ""}`;
      card.innerHTML = `
        <div><strong>[${esc(item.kind)}]</strong> ${esc(item.message)}</div>
        ${item.replacement ? `<div class="hint">Vorschlag: <code>${esc(item.replacement)}</code></div>` : ""}
      `;
      if (item.status === "pending") {
        const actions = document.createElement("div");
        actions.className = "btn-row";
        const okBtn = document.createElement("button");
        okBtn.className = "btn tiny primary";
        okBtn.textContent = "✓ Annehmen";
        okBtn.onclick = async () => {
          const applied = await invoke<boolean>("resolve_suggestion", { id: item.id, accept: true });
          if (applied && currentScene?.id === item.scene_ref.scene_id) {
            await loadScene(item.scene_ref.scene_id);
          }
          await refreshReviewQueue();
          toast(applied ? "Vorschlag übernommen" : "Als angenommen markiert", "ok");
        };
        const noBtn = document.createElement("button");
        noBtn.className = "btn tiny";
        noBtn.textContent = "✕ Verwerfen";
        noBtn.onclick = async () => {
          await invoke("resolve_suggestion", { id: item.id, accept: false });
          await refreshReviewQueue();
        };
        actions.append(okBtn, noBtn);
        card.appendChild(actions);
      } else {
        const st = document.createElement("span");
        st.className = "badge";
        st.textContent = item.status === "accepted" ? "Angenommen" : "Verworfen";
        card.appendChild(st);
      }
      list.appendChild(card);
    }
  } catch (e) {
    list.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
  }
}

async function refreshAiPanel() {
  try {
    const st = await invoke<any>("get_ai_status");
    const parts: string[] = [];
    parts.push(st.mistral_configured ? `Mistral: aktiv (${st.mistral_model})` : "Mistral: kein API-Key");
    parts.push(
      st.local_enabled
        ? "Lokal: aktiv"
        : st.local_compiled
        ? "Lokal: deaktiviert"
        : "Lokal: nicht einkompiliert"
    );
    $("ai-status-bar").textContent = parts.join(" · ");
  } catch {
    $("ai-status-bar").textContent = "KI-Status unbekannt";
  }
  if (!currentWork) return;
  try {
    cachedPrompts = await invoke<PromptTemplate[]>("list_prompts");
    const sel = $<HTMLSelectElement>("ai-prompt-select");
    sel.innerHTML = cachedPrompts
      .map((p, idx) => `<option value="${idx}">${esc(p.name)}</option>`)
      .join("");
  } catch {
    // ignore
  }
}

function openPromptsManager() {
  const box = $("prompts-editor-list");
  box.innerHTML = "";
  const addRow = (p: PromptTemplate) => {
    const card = document.createElement("div");
    card.className = "prompt-row-card";
    card.innerHTML = `
      <label>Name <input class="pr-name" value="${esc(p.name)}" /></label>
      <label>System-Prompt (optional) <input class="pr-sys" value="${esc(p.system || "")}" /></label>
      <label>Vorlage <textarea class="pr-tmpl" rows="2">${esc(p.template)}</textarea></label>
      <button type="button" class="btn tiny danger">Entfernen</button>
    `;
    card.querySelector("button")!.onclick = () => card.remove();
    box.appendChild(card);
  };
  for (const p of cachedPrompts) addRow(p);
  $("btn-add-prompt-row").onclick = () =>
    addRow({ name: "Neuer Prompt", system: null, template: "Analysiere:\n\n{scene}" });
  openModal("prompts-modal");
}

async function runAiComplete() {
  const user = $<HTMLTextAreaElement>("ai-user-input").value.trim();
  const system = $<HTMLInputElement>("ai-system-input").value.trim() || null;
  const task = $<HTMLSelectElement>("ai-task-select").value;
  if (!user) return toast("Bitte einen Prompt eingeben.", "warn");
  const outWrap = $("ai-output-wrap");
  const outEl = $("ai-output");
  outWrap.classList.remove("hidden");
  outEl.textContent = "KI denkt …";
  let acc = "";
  const onToken = new Channel<string>();
  onToken.onmessage = (tok) => {
    acc += tok;
    outEl.textContent = acc;
  };
  try {
    const full = await invoke<string>("ai_complete", { task, system, user, onToken });
    outEl.textContent = full;
  } catch (e) {
    outEl.textContent = `Fehler: ${e}`;
  }
}

async function runEntityExtraction() {
  if (!currentScene) return toast("Bitte zuerst eine Szene öffnen.", "warn");
  if (isDirty) await saveCurrentScene(true);
  const box = $("extract-preview");
  box.classList.remove("hidden");
  box.innerHTML = `<p class="hint">Extrahiere Figuren &amp; Glossar per KI …</p>`;
  try {
    const res = await invoke<any>("extract_scene_entities", { sceneId: currentScene.id });
    const chars = res.character_drafts || [];
    const gloss = res.glossary_drafts || [];
    box.innerHTML = `
      <strong>Gefunden:</strong> ${chars.length} Figuren, ${gloss.length} Glossar-Begriffe
      <ul>
        ${chars.map((c: any) => `<li>Figur: <strong>${esc(c.name)}</strong> (${esc((c.traits || []).join(", "))})</li>`).join("")}
        ${gloss.map((g: any) => `<li>Glossar: <strong>${esc(g.term)}</strong> – ${esc(g.definition)}</li>`).join("")}
      </ul>
      <div class="btn-row">
        <button id="btn-apply-extract" class="btn tiny primary">✓ In Projekt übernehmen</button>
        <button id="btn-cancel-extract" class="btn tiny">Verwerfen</button>
      </div>
    `;
    $("btn-cancel-extract").onclick = () => box.classList.add("hidden");
    $("btn-apply-extract").onclick = async () => {
      try {
        const applied = await invoke<any>("apply_extracted_entities", {
          characterDrafts: chars,
          glossaryDrafts: gloss,
          sceneRef: res.scene_ref,
        });
        box.classList.add("hidden");
        await refreshStructure();
        populateSceneMetaControls();
        toast(
          `Übernommen: ${(applied.log || []).length} Figuren-Updates, ${applied.glossary_added} Glossar-Einträge`,
          "ok"
        );
      } catch (err) {
        toast(`Übernehmen fehlgeschlagen: ${err}`, "error");
      }
    };
  } catch (e) {
    box.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
  }
}

async function runThesaurusLookup() {
  const term = $<HTMLInputElement>("thes-query").value.trim();
  if (!term) return;
  const register = $<HTMLSelectElement>("thes-register").value || null;
  const box = $("thes-results");
  try {
    const syns = await invoke<string[]>("thesaurus_lookup", {
      term,
      thesaurusPath: null,
      register,
    });
    box.innerHTML = "";
    if (syns.length === 0) {
      box.innerHTML = `<p class="hint">Keine Synonyme für „${esc(term)}“ gefunden.</p>`;
      return;
    }
    const wrap = document.createElement("div");
    for (const s of syns) {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "syn-chip";
      chip.textContent = s;
      chip.title = "Klicken, um im Editor einzufügen";
      chip.onclick = () => insertAtEditorCursor(s);
      wrap.appendChild(chip);
    }
    box.appendChild(wrap);
  } catch (e) {
    box.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
  }
}

async function refreshSnapshots() {
  const box = $("snapshots-list");
  const diffBox = $("diff-output");
  diffBox.classList.add("hidden");
  if (!currentScene) {
    box.innerHTML = `<p class="hint">Keine Szene ausgewählt.</p>`;
    return;
  }
  try {
    const snaps = await invoke<SnapshotInfo[]>("list_snapshots", { sceneId: currentScene.id });
    box.innerHTML = "";
    if (snaps.length === 0) {
      box.innerHTML = `<p class="hint">Noch keine Snapshots für diese Szene.</p>`;
      return;
    }
    for (const sn of [...snaps].reverse()) {
      const dt = sn.timestamp_secs ? new Date(sn.timestamp_secs * 1000).toLocaleString("de-DE") : sn.filename;
      const div = document.createElement("div");
      div.className = "snap-item";
      div.innerHTML = `
        <div><strong>#${sn.index + 1}</strong> · ${esc(dt)} (${sn.word_count} W.)</div>
        <div class="hint">${esc(sn.preview)}…</div>
        <div class="btn-row">
          <button class="btn tiny" data-act="diff">Diff zu aktuell</button>
          <button class="btn tiny primary" data-act="restore">Wiederherstellen</button>
        </div>
      `;
      div.querySelector<HTMLButtonElement>('[data-act="diff"]')!.onclick = async () => {
        try {
          const lines = await invoke<{ kind: string; text: string }[]>("diff_snapshots", {
            sceneId: currentScene!.id,
            older: sn.index,
            newer: null,
          });
          diffBox.classList.remove("hidden");
          diffBox.innerHTML = lines
            .map((l) => {
              const prefix = l.kind === "added" ? "+ " : l.kind === "removed" ? "- " : "  ";
              return `<div class="diff-line ${l.kind}">${esc(prefix + l.text)}</div>`;
            })
            .join("");
        } catch (e) {
          toast(`Diff-Fehler: ${e}`, "error");
        }
      };
      div.querySelector<HTMLButtonElement>('[data-act="restore"]')!.onclick = async () => {
        if (!confirm(`Snapshot #${sn.index + 1} wiederherstellen? Der aktuelle Stand wird vorher gesichert.`))
          return;
        try {
          const updated = await invoke<Scene>("restore_snapshot", {
            sceneId: currentScene!.id,
            index: sn.index,
          });
          currentScene = updated;
          $<HTMLTextAreaElement>("editor").value = updated.text;
          updateEditorCounters();
          setDirty(false);
          refreshSnapshots();
          toast("Snapshot wiederhergestellt", "ok");
        } catch (e) {
          toast(`Wiederherstellen fehlgeschlagen: ${e}`, "error");
        }
      };
      box.appendChild(div);
    }
  } catch (e) {
    box.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
  }
}

// ---------- Einstellungen ----------

const ROUTING_TASKS = [
  "punctuation_review",
  "dialogue_attribution",
  "style_feedback",
  "character_extraction",
  "glossary_extraction",
  "summarize",
];

async function loadAndApplyUiSettings() {
  try {
    const s = await invoke<AppSettings>("get_settings");
    applyTheme(s.dark_mode);
    applyFocus(s.focus_mode);
    lastProjectPath = s.last_project_path || "";
    if (lastProjectPath) {
      const btn = $("welcome-last");
      btn.classList.remove("hidden");
      btn.title = lastProjectPath;
    }
    $<HTMLInputElement>("set-api-key").value = s.mistral_api_key;
    $<HTMLInputElement>("set-model").value = s.mistral_model;
    $<HTMLInputElement>("set-local").checked = s.use_local;
    $<HTMLInputElement>("set-model-file").value = s.local_model_file;
    $<HTMLInputElement>("set-autodl").checked = s.auto_download_model;
    $<HTMLInputElement>("set-gpu").value = String(s.n_gpu_layers);
    $<HTMLInputElement>("set-dict").value = s.dict_path;
    $<HTMLInputElement>("set-thes").value = s.thesaurus_path;
    $<HTMLInputElement>("set-rules").value = s.nlprule_rules_path;
    $<HTMLInputElement>("set-tok").value = s.nlprule_tokenizer_path;
    $<HTMLInputElement>("set-goal").value = String(s.daily_word_goal);
    $<HTMLInputElement>("set-autosave").value = String(s.autosave_interval_secs ?? 30);
    $<HTMLInputElement>("set-smart-quotes").checked = s.smart_quotes ?? true;
    $<HTMLInputElement>("set-typewriter").checked = s.typewriter_mode ?? false;
    $<HTMLInputElement>("set-inline-highlights").checked = s.inline_highlights ?? true;
    $<HTMLInputElement>("set-dark").checked = s.dark_mode;
    $<HTMLInputElement>("set-auto-update").checked = s.auto_check_updates;
    configureAutoSave(featureCtx, s.autosave_interval_secs ?? 30);
    setEditorModes({
      smartQuotes: s.smart_quotes ?? true,
      typewriter: s.typewriter_mode ?? false,
      inlineHighlights: s.inline_highlights ?? true,
    });
    for (const task of ROUTING_TASKS) {
      const sel = document.getElementById(`route-${task}`) as HTMLSelectElement | null;
      if (sel && s.routing[task]) sel.value = s.routing[task];
    }
    if (s.auto_check_updates) {
      checkUpdatesQuietly();
    }
  } catch (e) {
    console.warn("Settings laden fehlgeschlagen:", e);
  }
}

async function applySettingsOneClick() {
  const val = (id: string) => $<HTMLInputElement>(id).value;
  const checked = (id: string) => $<HTMLInputElement>(id).checked;
  const routing: Record<string, string> = {};
  for (const task of ROUTING_TASKS) {
    const sel = document.getElementById(`route-${task}`) as HTMLSelectElement | null;
    if (sel) routing[task] = sel.value;
  }
  const settings: AppSettings = {
    mistral_api_key: val("set-api-key"),
    mistral_model: val("set-model") || "mistral-small-latest",
    use_local: checked("set-local"),
    local_model_file: val("set-model-file"),
    auto_download_model: checked("set-autodl"),
    n_gpu_layers: parseInt(val("set-gpu"), 10) || 0,
    routing,
    dict_path: val("set-dict"),
    thesaurus_path: val("set-thes"),
    nlprule_rules_path: val("set-rules"),
    nlprule_tokenizer_path: val("set-tok"),
    dark_mode: checked("set-dark"),
    focus_mode: $("app").classList.contains("focus-mode"),
    daily_word_goal: parseInt(val("set-goal"), 10) || 500,
    auto_check_updates: checked("set-auto-update"),
    last_project_path: lastProjectPath,
    autosave_interval_secs: Math.max(0, parseInt(val("set-autosave"), 10) || 0),
    smart_quotes: checked("set-smart-quotes"),
    typewriter_mode: checked("set-typewriter"),
    inline_highlights: checked("set-inline-highlights"),
  };
  applyTheme(settings.dark_mode);
  configureAutoSave(featureCtx, settings.autosave_interval_secs);
  setEditorModes({
    smartQuotes: settings.smart_quotes,
    typewriter: settings.typewriter_mode,
    inlineHighlights: settings.inline_highlights,
  });
  const progress = $("settings-progress");
  const bar = $<HTMLDivElement>("settings-progress-bar");
  const status = $("settings-status");
  progress.classList.remove("hidden");
  bar.style.width = "0%";
  status.textContent = "Wird übernommen …";
  const onProgress = new Channel<number>();
  onProgress.onmessage = (p) => {
    bar.style.width = `${Math.round(p * 100)}%`;
  };
  try {
    const summary = await invoke<string>("apply_settings", { settings, onProgress });
    status.textContent = summary;
    refreshAiPanel();
    toast("Einstellungen übernommen", "ok");
  } catch (e) {
    status.textContent = `Fehler: ${e}`;
    toast(`Einstellungen-Fehler: ${e}`, "error");
  } finally {
    progress.classList.add("hidden");
  }
}

// ---------- Updater ----------

function renderUpdateInfo(info: UpdateInfo) {
  latestUpdateInfo = info;
  const res = $("update-result");
  const installBtn = $("btn-install-update");
  const openBtn = $("btn-open-release");
  $("update-dot").classList.toggle("hidden", !info.update_available);

  if (info.update_available) {
    res.innerHTML = `
      <p><strong>Neue Version verfügbar: v${esc(info.latest_version)}</strong> (installiert: v${esc(info.current_version)})</p>
      <p class="hint">${esc(info.release_name)}</p>
      <pre class="code-preview">${esc(info.release_notes || "Keine Release-Notes hinterlegt.")}</pre>
    `;
    installBtn.classList.toggle("hidden", !info.download_url);
    openBtn.classList.remove("hidden");
  } else {
    res.innerHTML = `
      <p><strong>Du nutzt bereits die aktuellste Version (v${esc(info.current_version)}).</strong></p>
      <p class="hint">Neuestes Release auf GitHub: v${esc(info.latest_version)}</p>
    `;
    installBtn.classList.add("hidden");
    openBtn.classList.remove("hidden");
  }
}

async function checkUpdatesQuietly() {
  try {
    const info = await invoke<UpdateInfo>("check_for_update");
    latestUpdateInfo = info;
    if (info.update_available) {
      $("update-dot").classList.remove("hidden");
      toast(`Update verfügbar: v${info.latest_version}`, "info");
    }
  } catch {
    // Im Hintergrund still ignorieren (z. B. offline).
  }
}

async function checkUpdatesInteractive() {
  $("update-status").textContent = "Suche nach Updates auf GitHub …";
  try {
    const info = await invoke<UpdateInfo>("check_for_update");
    renderUpdateInfo(info);
    $("update-status").textContent = "";
  } catch (e) {
    $("update-status").textContent = `Fehler: ${e}`;
  }
}

async function installAvailableUpdate() {
  if (!latestUpdateInfo?.download_url || !latestUpdateInfo.asset_name) return;
  const prog = $("update-progress");
  const bar = $<HTMLDivElement>("update-progress-bar");
  const status = $("update-status");
  prog.classList.remove("hidden");
  bar.style.width = "0%";
  status.textContent = `Lade ${latestUpdateInfo.asset_name} herunter …`;
  const onProgress = new Channel<number>();
  onProgress.onmessage = (p) => {
    const pct = Math.round(p * 100);
    bar.style.width = `${pct}%`;
    status.textContent = `Download läuft … ${pct}%`;
  };
  try {
    await invoke<string>("download_and_install_update", {
      downloadUrl: latestUpdateInfo.download_url,
      assetName: latestUpdateInfo.asset_name,
      exitAfterLaunch: true,
      onProgress,
    });
    status.textContent = "Installer gestartet.";
  } catch (e) {
    status.textContent = `Update fehlgeschlagen: ${e}`;
    toast(`Update fehlgeschlagen: ${e}`, "error");
  } finally {
    prog.classList.add("hidden");
  }
}

// ---------- Event-Wiring ----------

function wireEvents() {
  // Haupt-Tabs
  document.querySelectorAll<HTMLButtonElement>("#main-tabs .tab").forEach((b) => {
    b.onclick = () => switchView(b.dataset.view!);
  });
  // Panel-Tabs
  document.querySelectorAll<HTMLButtonElement>(".panel-tab").forEach((b) => {
    b.onclick = () => switchPanel(b.dataset.panel!);
  });
  // World Sub-Tabs
  document.querySelectorAll<HTMLButtonElement>(".sub-tab").forEach((b) => {
    b.onclick = () => {
      document.querySelectorAll(".sub-tab").forEach((x) => x.classList.remove("active"));
      b.classList.add("active");
      $("world-glossary").classList.toggle("hidden", b.dataset.world !== "glossary");
      $("world-timeline").classList.toggle("hidden", b.dataset.world !== "timeline");
    };
  });
  // Modal schließen
  document.querySelectorAll<HTMLButtonElement>(".modal-close").forEach((b) => {
    b.onclick = () => closeModal(b.dataset.close!);
  });

  // Projekt-Buttons
  $("btn-new-project").onclick = () => openModal("new-project-modal");
  $("welcome-new").onclick = () => openModal("new-project-modal");
  $("btn-open-project").onclick = handleOpenProjectDialog;
  $("welcome-open").onclick = handleOpenProjectDialog;
  $("welcome-last").onclick = () => openProjectByPath(lastProjectPath);

  $("np-pick-folder").onclick = async () => {
    const dir = await invoke<string | null>("pick_folder", {
      title: "Zielordner für neues Projekt wählen",
    });
    if (dir) $<HTMLInputElement>("np-path").value = dir;
  };
  $("np-create").onclick = handleCreateProject;

  // Werk-Metadaten
  $("btn-work-meta").onclick = () => {
    if (!currentWork) return;
    $<HTMLInputElement>("wm-title").value = currentWork.title;
    $<HTMLSelectElement>("wm-kind").value = currentWork.kind;
    openModal("work-meta-modal");
  };
  $("wm-save").onclick = async () => {
    try {
      await invoke("update_work_meta", {
        title: $<HTMLInputElement>("wm-title").value,
        kind: $<HTMLSelectElement>("wm-kind").value,
      });
      closeModal("work-meta-modal");
      await refreshStructure();
      toast("Werk-Daten aktualisiert", "ok");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };

  // Teil hinzufügen
  $("btn-add-part").onclick = async () => {
    if (!currentWork) return;
    const def = currentWork.kind === "stage" ? `Akt ${currentWork.parts.length + 1}` : `Teil ${currentWork.parts.length + 1}`;
    const title = prompt("Titel des neuen Teils / Akts:", def);
    if (title && title.trim()) {
      await invoke("add_part", { title: title.trim() });
      await refreshStructure();
    }
  };

  // Kapitel-Modal speichern
  $("cm-save").onclick = async () => {
    const targetRaw = $<HTMLInputElement>("cm-target").value.trim();
    const wordTarget = targetRaw ? parseInt(targetRaw, 10) : null;
    try {
      await invoke("update_chapter", {
        chapterId: $<HTMLInputElement>("cm-id").value,
        title: $<HTMLInputElement>("cm-title").value,
        wordTarget,
        status: $<HTMLSelectElement>("cm-status").value,
      });
      closeModal("chapter-modal");
      await refreshStructure();
      toast("Kapitel gespeichert", "ok");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };

  // Editor & Metadaten
  $("toggle-scene-meta").onclick = () => $("scene-meta-drawer").classList.toggle("hidden");
  $("save-scene").onclick = () => saveCurrentScene(false);
  const markDirty = () => {
    updateEditorCounters();
    setDirty(true);
    scheduleRecoveryDraft(featureCtx);
    scheduleInlineDiagnostics(featureCtx);
  };
  $("editor").oninput = markDirty;
  $("scene-title-input").oninput = () => setDirty(true);
  $("scene-status-select").onchange = () => setDirty(true);
  $("scene-pov-select").onchange = () => setDirty(true);
  $("scene-time-input").oninput = () => setDirty(true);
  $("scene-summary-input").oninput = () => setDirty(true);

  // Corkboard
  $("refresh-corkboard").onclick = renderCorkboard;

  // Figuren
  $("btn-new-character").onclick = () => loadCharacterIntoForm(null);
  $("btn-add-relation").onclick = () => renderRelationRow({ target_id: "", kind: "", note: null });
  $("character-form").onsubmit = async (ev) => {
    ev.preventDefault();
    const firstVal = $<HTMLSelectElement>("char-first-app").value;
    let first_appearance: SceneRef | null = null;
    if (firstVal.includes("::")) {
      const [chapter_id, scene_id] = firstVal.split("::");
      first_appearance = { chapter_id, scene_id };
    }
    const relations: Relation[] = [];
    document.querySelectorAll<HTMLElement>("#char-relations-list .relation-row").forEach((row) => {
      const target_id = (row.querySelector(".rel-target") as HTMLSelectElement).value;
      const kind = (row.querySelector(".rel-kind") as HTMLInputElement).value.trim();
      const note = (row.querySelector(".rel-note") as HTMLInputElement).value.trim() || null;
      if (target_id && kind) relations.push({ target_id, kind, note });
    });
    const splitCsv = (s: string) =>
      s
        .split(",")
        .map((x) => x.trim())
        .filter(Boolean);
    const character: Character = {
      id: $<HTMLInputElement>("char-id").value,
      name: $<HTMLInputElement>("char-name").value.trim(),
      aliases: splitCsv($<HTMLInputElement>("char-aliases").value),
      traits: splitCsv($<HTMLInputElement>("char-traits").value),
      arc: $<HTMLTextAreaElement>("char-arc").value.trim() || null,
      first_appearance,
      relations,
    };
    try {
      selectedCharId = await invoke<string>("upsert_character", { character });
      await refreshStructure();
      renderCharactersView();
      populateSceneMetaControls();
      toast("Figur gespeichert", "ok");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };
  $("btn-delete-character").onclick = async () => {
    if (!selectedCharId || !confirm("Figur wirklich löschen?")) return;
    await invoke("delete_character", { characterId: selectedCharId });
    selectedCharId = null;
    await refreshStructure();
    renderCharactersView();
    populateSceneMetaControls();
    toast("Figur gelöscht", "ok");
  };

  // Glossar
  $("btn-new-glossary").onclick = () => loadGlossaryIntoForm(null);
  $("glossary-form").onsubmit = async (ev) => {
    ev.preventDefault();
    const orig = $<HTMLInputElement>("gloss-orig-term").value || null;
    const entry: GlossaryEntry = {
      term: $<HTMLInputElement>("gloss-term").value.trim(),
      definition: $<HTMLTextAreaElement>("gloss-def").value.trim(),
      occurrences: [],
    };
    try {
      await invoke("upsert_glossary_entry", { originalTerm: orig, entry });
      selectedGlossTerm = entry.term;
      await refreshStructure();
      renderGlossaryView();
      toast("Glossar-Eintrag gespeichert", "ok");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };
  $("btn-delete-glossary").onclick = async () => {
    if (!selectedGlossTerm || !confirm(`Begriff „${selectedGlossTerm}“ löschen?`)) return;
    await invoke("delete_glossary_entry", { term: selectedGlossTerm });
    selectedGlossTerm = null;
    await refreshStructure();
    renderGlossaryView();
    toast("Glossar-Eintrag gelöscht", "ok");
  };

  // Timeline
  $("btn-new-timeline").onclick = () => loadTimelineIntoForm(null);
  $("timeline-form").onsubmit = async (ev) => {
    ev.preventDefault();
    const scene_refs: SceneRef[] = [];
    document
      .querySelectorAll<HTMLButtonElement>("#tl-scenes-picker .chip-toggle.selected")
      .forEach((b) => {
        const [chapter_id, scene_id] = (b.dataset.ref || "").split("::");
        if (chapter_id && scene_id) scene_refs.push({ chapter_id, scene_id });
      });
    const event: TimelineEvent = {
      id: $<HTMLInputElement>("tl-id").value,
      title: $<HTMLInputElement>("tl-title").value.trim(),
      time_marker: $<HTMLInputElement>("tl-marker").value.trim(),
      description: $<HTMLTextAreaElement>("tl-desc").value.trim() || null,
      scene_refs,
    };
    try {
      selectedTimelineId = await invoke<string>("upsert_timeline_event", { event });
      await refreshStructure();
      renderTimelineView();
      toast("Timeline-Ereignis gespeichert", "ok");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };
  $("btn-delete-timeline").onclick = async () => {
    if (!selectedTimelineId || !confirm("Ereignis wirklich löschen?")) return;
    await invoke("delete_timeline_event", { eventId: selectedTimelineId });
    selectedTimelineId = null;
    await refreshStructure();
    renderTimelineView();
    toast("Ereignis gelöscht", "ok");
  };

  // Statistik & Export
  $("refresh-stats").onclick = refreshStats;
  $("btn-export-file").onclick = handleExportFile;
  $("btn-export-preview").onclick = handleExportPreview;
  $("btn-series-generate").onclick = async () => {
    if (!currentWork) return toast("Kein Projekt geöffnet.", "warn");
    try {
      $("series-preview").textContent = await invoke<string>("series_context");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };
  $("btn-series-copy").onclick = async () => {
    await navigator.clipboard.writeText($("series-preview").textContent || "");
    toast("Serien-Kontext in Zwischenablage kopiert", "ok");
  };
  $("btn-series-save").onclick = async () => {
    if (!currentWork) return;
    const text = await invoke<string>("series_context");
    $("series-preview").textContent = text;
    const destPath = await invoke<string | null>("pick_save_file", {
      title: "Serien-Kontext speichern",
      defaultName: "serien-kontext.md",
      extension: "md",
    });
    if (destPath) {
      await invoke("save_text_file", { destPath, content: text });
      toast("Serien-Kontext gespeichert", "ok");
    }
  };

  // Analyse-Panel
  $("btn-analyze-scene").onclick = runSceneAnalysis;
  $("btn-spellcheck").onclick = runSpellcheck;
  $("btn-continuity").onclick = runContinuity;

  // Review-Panel
  $("btn-enqueue-review").onclick = async () => {
    if (!currentScene) return toast("Keine Szene geöffnet.", "warn");
    if (isDirty) await saveCurrentScene(true);
    try {
      const added = await invoke<number>("enqueue_scene_review", { sceneId: currentScene.id });
      await refreshReviewQueue();
      toast(`${added} neue Vorschläge eingereiht`, "ok");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };
  $("btn-refresh-review").onclick = refreshReviewQueue;
  $("btn-clear-review").onclick = async () => {
    const removed = await invoke<number>("clear_resolved_suggestions");
    await refreshReviewQueue();
    toast(`${removed} erledigte Einträge entfernt`, "info");
  };

  // KI-Panel
  $("btn-manage-prompts").onclick = openPromptsManager;
  $("btn-save-prompts").onclick = async () => {
    const prompts: PromptTemplate[] = [];
    document.querySelectorAll<HTMLElement>("#prompts-editor-list .prompt-row-card").forEach((c) => {
      const name = (c.querySelector(".pr-name") as HTMLInputElement).value.trim();
      const system = (c.querySelector(".pr-sys") as HTMLInputElement).value.trim() || null;
      const template = (c.querySelector(".pr-tmpl") as HTMLTextAreaElement).value;
      if (name && template) prompts.push({ name, system, template });
    });
    try {
      await invoke("save_prompts", { prompts });
      closeModal("prompts-modal");
      await refreshAiPanel();
      toast("Prompt-Bibliothek gespeichert", "ok");
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };
  $("btn-apply-prompt").onclick = async () => {
    const idx = parseInt($<HTMLSelectElement>("ai-prompt-select").value, 10);
    const tmpl = cachedPrompts[idx];
    if (!tmpl) return;
    const sceneText = $<HTMLTextAreaElement>("editor").value;
    try {
      const rendered = await invoke<string>("render_prompt", {
        name: tmpl.name,
        sceneText,
      });
      $<HTMLInputElement>("ai-system-input").value = tmpl.system || "";
      $<HTMLTextAreaElement>("ai-user-input").value = rendered;
    } catch (e) {
      toast(`Fehler: ${e}`, "error");
    }
  };
  $("btn-ai-run").onclick = runAiComplete;
  $("btn-ai-extract").onclick = runEntityExtraction;
  $("btn-ai-copy").onclick = async () => {
    await navigator.clipboard.writeText($("ai-output").textContent || "");
    toast("KI-Antwort kopiert", "ok");
  };
  $("btn-ai-insert").onclick = () => insertAtEditorCursor("\n\n" + ($("ai-output").textContent || ""));

  // Thesaurus
  $("btn-thes-lookup").onclick = runThesaurusLookup;
  $("thes-query").onkeydown = (e) => {
    if (e.key === "Enter") runThesaurusLookup();
  };

  // Historie
  $("btn-refresh-snaps").onclick = refreshSnapshots;

  // Einstellungen & Datei-Picker
  $("open-settings").onclick = () => {
    openModal("settings-modal");
    loadAndApplyUiSettings();
  };
  $("apply-settings").onclick = applySettingsOneClick;
  document.querySelectorAll<HTMLButtonElement>(".pick-file-btn").forEach((btn) => {
    btn.onclick = async () => {
      const ext = btn.dataset.ext;
      const path = await invoke<string | null>("pick_file", {
        title: "Datei auswählen",
        extensions: ext ? [ext] : null,
      });
      if (path) $<HTMLInputElement>(btn.dataset.target!).value = path;
    };
  });
  $("btn-download-model").onclick = async () => {
    const prog = $("settings-progress");
    const bar = $<HTMLDivElement>("settings-progress-bar");
    const status = $("settings-status");
    prog.classList.remove("hidden");
    status.textContent = "Lade lokales Sprachmodell herunter …";
    const onProgress = new Channel<number>();
    onProgress.onmessage = (p) => {
      bar.style.width = `${Math.round(p * 100)}%`;
      status.textContent = `Modell-Download … ${Math.round(p * 100)}%`;
    };
    try {
      const path = await invoke<string>("ensure_local_model", { onProgress });
      $<HTMLInputElement>("set-model-file").value = path;
      status.textContent = `Modell geladen: ${path}`;
      toast("Lokales Modell heruntergeladen", "ok");
    } catch (e) {
      status.textContent = `Download-Fehler: ${e}`;
    } finally {
      prog.classList.add("hidden");
    }
  };

  // Theme & Fokus
  $("toggle-theme").onclick = async () => {
    const dark = document.documentElement.dataset.theme !== "light";
    applyTheme(!dark);
    try {
      const s = await invoke<AppSettings>("get_settings");
      s.dark_mode = !dark;
      await invoke("apply_settings", { settings: s, onProgress: new Channel<number>() });
    } catch {
      // ignore
    }
  };
  $("toggle-focus").onclick = () => {
    applyFocus(!$("app").classList.contains("focus-mode"));
  };

  // Updater
  $("open-updater").onclick = async () => {
    const v = await invoke<string>("get_app_version");
    $("update-current-info").textContent = `Installierte Version: v${v}`;
    if (latestUpdateInfo) renderUpdateInfo(latestUpdateInfo);
    openModal("update-modal");
  };
  $("btn-check-update").onclick = checkUpdatesInteractive;
  $("btn-install-update").onclick = installAvailableUpdate;
  $("btn-open-release").onclick = () => {
    if (latestUpdateInfo?.html_url) invoke("open_url", { url: latestUpdateInfo.html_url });
  };

  // Tastenkürzel (Strg+S speichern, Esc schließt Modals)
  window.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (currentScene) saveCurrentScene(false);
    }
    if (e.key === "Escape") {
      document.querySelectorAll(".modal:not(.hidden)").forEach((m) => m.classList.add("hidden"));
    }
  });
}

const featureCtx: FeatureContext = {
  getWork: () => currentWork,
  getScene: () => currentScene,
  isDirty: () => isDirty,
  setDirty,
  saveCurrentScene,
  loadScene,
  refreshStructure,
  switchView,
  openModal,
  closeModal,
  toast,
  updateEditorCounters,
  selectCharacterById: (id: string) => {
    selectedCharId = id;
    switchView("characters");
  },
  selectGlossaryByTerm: (term: string) => {
    selectedGlossTerm = term;
    switchView("world");
  },
  refreshWorldViews: () => {
    renderCharactersView();
    renderGlossaryView();
    renderTimelineView();
    populateSceneMetaControls();
  },
};

async function init() {
  wireEvents();
  initSearchAndReplace(featureCtx);
  initEditorEnhancements(featureCtx);
  initImportAndResources(featureCtx);
  initBackupAndGit(featureCtx);
  initAutoWorldAndStructureAdvisor(featureCtx);
  try {
    const v = await invoke<string>("get_app_version");
    $("version-badge").textContent = `v${v}`;
  } catch {
    // Fallback
  }
  await loadAndApplyUiSettings();
}

init();
