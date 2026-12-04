import { invoke, Channel } from "@tauri-apps/api/core";

export interface FeatureContext {
  getWork: () => any | null;
  getScene: () => any | null;
  isDirty: () => boolean;
  setDirty: (d: boolean) => void;
  saveCurrentScene: (silent: boolean) => Promise<void>;
  loadScene: (sceneId: string) => Promise<void>;
  refreshStructure: () => Promise<void>;
  switchView: (view: string) => void;
  openModal: (id: string) => void;
  closeModal: (id: string) => void;
  toast: (msg: string, kind?: "info" | "ok" | "warn" | "error") => void;
  updateEditorCounters: () => void;
  selectCharacterById: (id: string) => void;
  selectGlossaryByTerm: (term: string) => void;
  refreshWorldViews: () => void;
}

const $ = <T extends HTMLElement = HTMLElement>(id: string) =>
  document.getElementById(id) as T;

function esc(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

// ---------- 1. Auto-Save & Crash-Recovery ----------

let autosaveTimer: number | null = null;
let recoveryDebounce: number | null = null;
let autosaveIntervalSecs = 30;

export function configureAutoSave(ctx: FeatureContext, intervalSecs: number) {
  autosaveIntervalSecs = Math.max(0, intervalSecs);
  if (autosaveTimer !== null) {
    window.clearInterval(autosaveTimer);
    autosaveTimer = null;
  }
  const statusEl = $("autosave-status");
  if (autosaveIntervalSecs === 0) {
    if (statusEl) statusEl.textContent = "Auto-Save: aus";
    return;
  }
  if (statusEl) statusEl.textContent = `Auto-Save: alle ${autosaveIntervalSecs}s`;
  autosaveTimer = window.setInterval(async () => {
    if (ctx.isDirty() && ctx.getScene()) {
      await ctx.saveCurrentScene(true);
      const now = new Date().toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" });
      if (statusEl) statusEl.textContent = `Auto-Save: ${now}`;
    }
  }, autosaveIntervalSecs * 1000);
}

export function scheduleRecoveryDraft(ctx: FeatureContext) {
  if (recoveryDebounce !== null) window.clearTimeout(recoveryDebounce);
  recoveryDebounce = window.setTimeout(async () => {
    const sc = ctx.getScene();
    if (!sc || !ctx.isDirty()) return;
    const text = $<HTMLTextAreaElement>("editor").value;
    try {
      await invoke("write_recovery", { sceneId: sc.id, text });
    } catch {
      // still ignorieren
    }
  }, 1800);
}

export async function checkAndShowRecoveries(ctx: FeatureContext) {
  try {
    const list = await invoke<{ scene_id: string; text: string; word_count: number }[]>(
      "list_recoveries"
    );
    if (!list.length) return;
    const box = $("recovery-list");
    box.innerHTML = "";
    for (const item of list) {
      const card = document.createElement("div");
      card.className = "review-item";
      card.innerHTML = `
        <div><strong>Szene ${esc(item.scene_id.slice(0, 8))}…</strong> (${item.word_count} Wörter)</div>
        <div class="hint">${esc(item.text.slice(0, 120))}…</div>
      `;
      const row = document.createElement("div");
      row.className = "btn-row";
      const restoreBtn = document.createElement("button");
      restoreBtn.className = "btn tiny primary";
      restoreBtn.textContent = "↩ Wiederherstellen";
      restoreBtn.onclick = async () => {
        try {
          await invoke("restore_recovery", { sceneId: item.scene_id });
          card.remove();
          await ctx.refreshStructure();
          await ctx.loadScene(item.scene_id);
          ctx.toast("Entwurf wiederhergestellt", "ok");
          if (box.children.length === 0) ctx.closeModal("recovery-modal");
        } catch (e) {
          ctx.toast(`Wiederherstellung fehlgeschlagen: ${e}`, "error");
        }
      };
      const discardBtn = document.createElement("button");
      discardBtn.className = "btn tiny";
      discardBtn.textContent = "Verwerfen";
      discardBtn.onclick = async () => {
        await invoke("discard_recovery", { sceneId: item.scene_id });
        card.remove();
        if (box.children.length === 0) ctx.closeModal("recovery-modal");
      };
      row.append(restoreBtn, discardBtn);
      card.appendChild(row);
      box.appendChild(card);
    }
    ctx.openModal("recovery-modal");
  } catch {
    // ignore
  }
}

// ---------- 2. Projektweite Suche & Ersetzen ----------

export function initSearchAndReplace(ctx: FeatureContext) {
  const buildQuery = () => ({
    query: $<HTMLInputElement>("srch-query").value,
    case_sensitive: $<HTMLInputElement>("srch-case").checked,
    use_regex: $<HTMLInputElement>("srch-regex").checked,
  });

  const runSearch = async () => {
    const q = buildQuery();
    if (!q.query) return ctx.toast("Bitte Suchbegriff eingeben.", "warn");
    const status = $("srch-status");
    const box = $("srch-results");
    try {
      const hits = await invoke<
        {
          kind: string;
          id: string;
          title: string;
          subtitle: string;
          line_no: number;
          offset: number;
          len: number;
          snippet: string;
        }[]
      >("search_project", { query: q });
      status.textContent = `${hits.length} Treffer gefunden.`;
      box.innerHTML = "";
      if (hits.length === 0) {
        box.innerHTML = `<p class="hint">Keine Treffer.</p>`;
        return;
      }
      for (const h of hits) {
        const div = document.createElement("div");
        div.className = "finding info clickable";
        div.innerHTML = `
          <div><strong>[${esc(h.subtitle)}] ${esc(h.title)}</strong> (Z. ${h.line_no})</div>
          <div class="hint">${esc(h.snippet)}</div>
        `;
        div.onclick = async () => {
          ctx.closeModal("search-modal");
          if (h.kind === "scene") {
            ctx.switchView("editor");
            await ctx.loadScene(h.id);
            const ta = $<HTMLTextAreaElement>("editor");
            const idx = q.case_sensitive
              ? ta.value.indexOf(q.query)
              : ta.value.toLowerCase().indexOf(q.query.toLowerCase());
            if (idx >= 0) {
              ta.focus();
              ta.setSelectionRange(idx, idx + Math.max(1, q.query.length));
            }
          } else if (h.kind === "character") {
            ctx.selectCharacterById(h.id);
          } else if (h.kind === "glossary") {
            ctx.selectGlossaryByTerm(h.id);
          }
        };
        box.appendChild(div);
      }
    } catch (e) {
      status.textContent = `Fehler: ${e}`;
    }
  };

  const runReplace = async (onlyCurrent: boolean) => {
    const q = buildQuery();
    if (!q.query) return ctx.toast("Bitte Suchbegriff eingeben.", "warn");
    const replacement = $<HTMLInputElement>("srch-replace").value;
    const sc = ctx.getScene();
    if (onlyCurrent && !sc) return ctx.toast("Keine Szene geöffnet.", "warn");
    if (
      !onlyCurrent &&
      !confirm(
        `Alle Vorkommen von „${q.query}“ im gesamten Projekt durch „${replacement}“ ersetzen? (Vorher werden automatisch Snapshots erstellt.)`
      )
    ) {
      return;
    }
    if (ctx.isDirty()) await ctx.saveCurrentScene(true);
    try {
      const res = await invoke<{ replacements: number; modified_scenes: string[] }>(
        "replace_in_project",
        {
          query: q,
          replacement,
          sceneIdFilter: onlyCurrent ? sc.id : null,
        }
      );
      ctx.toast(
        `${res.replacements} Ersetzungen in ${res.modified_scenes.length} Szene(n) durchgeführt`,
        "ok"
      );
      if (sc && res.modified_scenes.includes(sc.id)) {
        await ctx.loadScene(sc.id);
      }
      await ctx.refreshStructure();
      await runSearch();
    } catch (e) {
      ctx.toast(`Ersetzen fehlgeschlagen: ${e}`, "error");
    }
  };

  $("btn-open-search").onclick = () => {
    ctx.openModal("search-modal");
    $<HTMLInputElement>("srch-query").focus();
  };
  $("btn-srch-run").onclick = runSearch;
  $("srch-query").onkeydown = (e) => {
    if (e.key === "Enter") runSearch();
  };
  $("btn-srch-replace-scene").onclick = () => runReplace(true);
  $("btn-srch-replace-all").onclick = () => runReplace(false);

  window.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      if (ctx.getWork()) {
        ctx.openModal("search-modal");
        $<HTMLInputElement>("srch-query").focus();
      }
    }
  });
}

// ---------- 3. Formatierungs-Toolbar, Smart Quotes, Typewriter, Inline-Markierungen & Split-View ----------

interface InlineDiag {
  kind: "punctuation" | "filler" | "spelling";
  utf16_start: number;
  utf16_end: number;
  message: string;
  suggestions: string[];
}

let smartQuotesEnabled = true;
let typewriterEnabled = false;
let highlightsEnabled = true;
let diagDebounce: number | null = null;

export function setEditorModes(opts: {
  smartQuotes: boolean;
  typewriter: boolean;
  inlineHighlights: boolean;
}) {
  smartQuotesEnabled = opts.smartQuotes;
  typewriterEnabled = opts.typewriter;
  highlightsEnabled = opts.inlineHighlights;
  syncEditorModeButtons();
}

function syncEditorModeButtons() {
  $("toggle-smart-quotes")?.classList.toggle("active-toggle", smartQuotesEnabled);
  $("toggle-typewriter")?.classList.toggle("active-toggle", typewriterEnabled);
  $("toggle-highlights")?.classList.toggle("active-toggle", highlightsEnabled);
  const stage = document.querySelector(".editor-stage");
  if (stage) stage.classList.toggle("no-backdrop", !highlightsEnabled);
  if (!highlightsEnabled) {
    $("inline-diag-bar")?.classList.add("hidden");
  }
}

function renderBackdrop(text: string, diags: InlineDiag[]) {
  const backdrop = $("editor-backdrop");
  if (!backdrop) return;
  if (!highlightsEnabled || diags.length === 0) {
    backdrop.innerHTML = esc(text) + "\n";
    return;
  }
  let html = "";
  let cursor = 0;
  for (const d of diags) {
    const s = Math.max(cursor, d.utf16_start);
    const e = Math.max(s, Math.min(text.length, d.utf16_end));
    if (s > cursor) html += esc(text.slice(cursor, s));
    if (e > s) {
      html += `<mark class="hl-${d.kind}">${esc(text.slice(s, e))}</mark>`;
      cursor = e;
    }
  }
  if (cursor < text.length) html += esc(text.slice(cursor));
  backdrop.innerHTML = html + "\n";
}

export function scheduleInlineDiagnostics(ctx: FeatureContext) {
  const ta = $<HTMLTextAreaElement>("editor");
  if (!highlightsEnabled) {
    $("inline-diag-bar").classList.add("hidden");
    return;
  }
  if (diagDebounce !== null) window.clearTimeout(diagDebounce);
  diagDebounce = window.setTimeout(async () => {
    if (!ctx.getScene()) return;
    const text = ta.value;
    try {
      const diags = await invoke<InlineDiag[]>("inline_diagnostics", { text });
      renderBackdrop(text, diags);
      const bar = $("inline-diag-bar");
      bar.innerHTML = "";
      if (diags.length === 0) {
        bar.classList.add("hidden");
        return;
      }
      bar.classList.remove("hidden");
      for (const d of diags.slice(0, 18)) {
        const chip = document.createElement("span");
        chip.className = `diag-chip ${d.kind}`;
        chip.title = d.message;
        const label = document.createElement("span");
        label.textContent = d.message;
        label.onclick = () => {
          ta.focus();
          ta.setSelectionRange(d.utf16_start, d.utf16_end);
        };
        chip.appendChild(label);
        if (d.suggestions.length > 0 && d.kind !== "filler") {
          const fix = document.createElement("span");
          fix.className = "fix-link";
          fix.textContent = `✓ ${d.suggestions[0]}`;
          fix.title = `Ersetzen durch „${d.suggestions[0]}“`;
          fix.onclick = (ev) => {
            ev.stopPropagation();
            ta.value =
              ta.value.slice(0, d.utf16_start) +
              d.suggestions[0] +
              ta.value.slice(d.utf16_end);
            ctx.updateEditorCounters();
            ctx.setDirty(true);
            scheduleInlineDiagnostics(ctx);
          };
          chip.appendChild(fix);
        }
        bar.appendChild(chip);
      }
    } catch {
      // ignore
    }
  }, 450);
}

function centerEditorCursor() {
  if (!typewriterEnabled) return;
  const ta = $<HTMLTextAreaElement>("editor");
  const pos = ta.selectionStart ?? 0;
  const linesBefore = ta.value.slice(0, pos).split("\n").length;
  const lineHeight = parseFloat(getComputedStyle(ta).lineHeight) || 28;
  const targetScroll = Math.max(0, linesBefore * lineHeight - ta.clientHeight / 2);
  ta.scrollTop = targetScroll;
  const backdrop = $("editor-backdrop");
  if (backdrop) backdrop.scrollTop = ta.scrollTop;
}

export function refreshSplitSceneOptions(ctx: FeatureContext) {
  const work = ctx.getWork();
  const sel = $<HTMLSelectElement>("split-scene-select");
  if (!work || !sel) return;
  const prev = sel.value;
  sel.innerHTML = `<option value="">— Referenz-Szene wählen —</option>`;
  for (const part of work.parts) {
    for (const ch of part.chapters) {
      for (const sc of ch.scenes) {
        const opt = document.createElement("option");
        opt.value = sc.id;
        opt.textContent = `Kap. ${ch.number}: ${sc.title || "(ohne Titel)"}`;
        sel.appendChild(opt);
      }
    }
  }
  if (prev) sel.value = prev;
}

export function initEditorEnhancements(ctx: FeatureContext) {
  const ta = $<HTMLTextAreaElement>("editor");
  const backdrop = $("editor-backdrop");

  // Scroll-Sync zwischen Textarea und Highlight-Backdrop
  ta.addEventListener("scroll", () => {
    if (backdrop) backdrop.scrollTop = ta.scrollTop;
  });
  ta.addEventListener("keyup", centerEditorCursor);
  ta.addEventListener("click", centerEditorCursor);

  // Automatische deutsche Anführungszeichen („…“)
  ta.addEventListener("keydown", (e) => {
    if (!smartQuotesEnabled || e.key !== '"' || e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    const start = ta.selectionStart ?? 0;
    const end = ta.selectionEnd ?? 0;
    if (end > start) {
      const sel = ta.value.slice(start, end);
      ta.value = ta.value.slice(0, start) + `„${sel}“` + ta.value.slice(end);
      ta.setSelectionRange(start + 1, end + 1);
    } else {
      const prevChar = start > 0 ? ta.value[start - 1] : " ";
      const open = /\s|[(\[—–\n]/.test(prevChar);
      const ch = open ? "„" : "“";
      ta.value = ta.value.slice(0, start) + ch + ta.value.slice(end);
      ta.setSelectionRange(start + 1, start + 1);
    }
    ctx.updateEditorCounters();
    ctx.setDirty(true);
    scheduleRecoveryDraft(ctx);
    scheduleInlineDiagnostics(ctx);
  });

  // Formatierungs-Toolbar Buttons
  const wrapSelection = (before: string, after: string, fallback: string) => {
    if (!ctx.getScene()) return;
    const start = ta.selectionStart ?? 0;
    const end = ta.selectionEnd ?? 0;
    const sel = ta.value.slice(start, end) || fallback;
    ta.value = ta.value.slice(0, start) + before + sel + after + ta.value.slice(end);
    ta.focus();
    ta.setSelectionRange(start + before.length, start + before.length + sel.length);
    ctx.updateEditorCounters();
    ctx.setDirty(true);
    scheduleInlineDiagnostics(ctx);
  };

  document.querySelectorAll<HTMLButtonElement>("#format-toolbar [data-fmt]").forEach((btn) => {
    btn.onclick = () => {
      switch (btn.dataset.fmt) {
        case "bold":
          wrapSelection("**", "**", "fett");
          break;
        case "italic":
          wrapSelection("*", "*", "kursiv");
          break;
        case "heading":
          wrapSelection("\n### ", "\n", "Überschrift");
          break;
        case "quotes":
          wrapSelection("„", "“", "Rede");
          break;
        case "sep":
          wrapSelection("\n\n* * *\n\n", "", "");
          break;
      }
    };
  });

  $("toggle-smart-quotes").onclick = () => {
    smartQuotesEnabled = !smartQuotesEnabled;
    syncEditorModeButtons();
    ctx.toast(`Deutsche Anführungszeichen: ${smartQuotesEnabled ? "an" : "aus"}`, "info");
  };
  $("toggle-typewriter").onclick = () => {
    typewriterEnabled = !typewriterEnabled;
    syncEditorModeButtons();
    if (typewriterEnabled) centerEditorCursor();
    ctx.toast(`Schreibmaschinen-Modus: ${typewriterEnabled ? "an" : "aus"}`, "info");
  };
  $("toggle-highlights").onclick = () => {
    highlightsEnabled = !highlightsEnabled;
    syncEditorModeButtons();
    if (highlightsEnabled) scheduleInlineDiagnostics(ctx);
  };

  // Split-View
  $("toggle-split").onclick = () => {
    const pane = $("split-pane");
    const opening = pane.classList.contains("hidden");
    pane.classList.toggle("hidden", !opening);
    $("toggle-split").classList.toggle("active-toggle", opening);
    if (opening) refreshSplitSceneOptions(ctx);
  };
  $("close-split").onclick = () => {
    $("split-pane").classList.add("hidden");
    $("toggle-split").classList.remove("active-toggle");
  };
  $<HTMLSelectElement>("split-scene-select").onchange = async (ev) => {
    const sid = (ev.target as HTMLSelectElement).value;
    const box = $("split-content");
    if (!sid) {
      box.textContent = "";
      return;
    }
    try {
      const sc = await invoke<{ title: string; text: string }>("get_scene", { sceneId: sid });
      box.textContent = `${sc.title}\n\n${sc.text}`;
    } catch (e) {
      box.textContent = `Fehler: ${e}`;
    }
  };

  syncEditorModeButtons();
}

// ---------- 4. Drag & Drop ----------

interface DragPayload {
  kind: "scene" | "chapter";
  id: string;
}

let activeDrag: DragPayload | null = null;

export function attachTreeDragAndDrop(
  row: HTMLElement,
  kind: "part" | "chapter" | "scene",
  id: string,
  parentId: string,
  index: number,
  onReordered: () => Promise<void>
) {
  if (kind === "scene" || kind === "chapter") {
    row.draggable = true;
    row.ondragstart = (e) => {
      activeDrag = { kind, id };
      e.dataTransfer?.setData("text/plain", `${kind}:${id}`);
    };
    row.ondragend = () => {
      activeDrag = null;
      document.querySelectorAll(".drag-over").forEach((el) => el.classList.remove("drag-over"));
    };
  }
  row.ondragover = (e) => {
    if (!activeDrag) return;
    if (activeDrag.kind === "scene" && (kind === "scene" || kind === "chapter")) {
      e.preventDefault();
      row.classList.add("drag-over");
    } else if (activeDrag.kind === "chapter" && (kind === "chapter" || kind === "part")) {
      e.preventDefault();
      row.classList.add("drag-over");
    }
  };
  row.ondragleave = () => row.classList.remove("drag-over");
  row.ondrop = async (e) => {
    e.preventDefault();
    row.classList.remove("drag-over");
    if (!activeDrag || activeDrag.id === id) return;
    const drag = activeDrag;
    activeDrag = null;
    if (drag.kind === "scene" && kind === "scene") {
      await invoke("reorder_scene_to", {
        sceneId: drag.id,
        targetChapterId: parentId,
        targetIndex: index,
      });
      await onReordered();
    } else if (drag.kind === "scene" && kind === "chapter") {
      await invoke("reorder_scene_to", {
        sceneId: drag.id,
        targetChapterId: id,
        targetIndex: null,
      });
      await onReordered();
    } else if (drag.kind === "chapter" && kind === "chapter") {
      await invoke("reorder_chapter_to", {
        chapterId: drag.id,
        targetPartId: parentId,
        targetIndex: index,
      });
      await onReordered();
    } else if (drag.kind === "chapter" && kind === "part") {
      await invoke("reorder_chapter_to", {
        chapterId: drag.id,
        targetPartId: id,
        targetIndex: null,
      });
      await onReordered();
    }
  };
}

export function attachCardDragAndDrop(
  card: HTMLElement,
  sceneId: string,
  chapterId: string,
  indexInChapter: number,
  onReordered: () => Promise<void>
) {
  card.draggable = true;
  card.ondragstart = (e) => {
    activeDrag = { kind: "scene", id: sceneId };
    e.dataTransfer?.setData("text/plain", `scene:${sceneId}`);
  };
  card.ondragend = () => {
    activeDrag = null;
    document.querySelectorAll(".drag-over").forEach((el) => el.classList.remove("drag-over"));
  };
  card.ondragover = (e) => {
    if (activeDrag?.kind === "scene" && activeDrag.id !== sceneId) {
      e.preventDefault();
      card.classList.add("drag-over");
    }
  };
  card.ondragleave = () => card.classList.remove("drag-over");
  card.ondrop = async (e) => {
    e.preventDefault();
    card.classList.remove("drag-over");
    if (!activeDrag || activeDrag.kind !== "scene" || activeDrag.id === sceneId) return;
    const dragId = activeDrag.id;
    activeDrag = null;
    await invoke("reorder_scene_to", {
      sceneId: dragId,
      targetChapterId: chapterId,
      targetIndex: indexInChapter,
    });
    await onReordered();
  };
}

// ---------- 5. Import-Assistent & Ein-Klick-Ressourcen-Download ----------

export function initImportAndResources(ctx: FeatureContext) {
  $("btn-import-manuscript").onclick = async () => {
    if (!ctx.getWork()) return ctx.toast("Bitte zuerst ein Projekt öffnen.", "warn");
    const filePath = await invoke<string | null>("pick_file", {
      title: "Manuskript importieren (.docx, .md, .txt)",
      extensions: ["docx", "md", "markdown", "txt"],
    });
    if (!filePath) return;
    try {
      const res = await invoke<{ chapters: number; scenes: number; first_scene_id: string | null }>(
        "import_manuscript_file",
        { filePath }
      );
      await ctx.refreshStructure();
      if (res.first_scene_id) {
        ctx.switchView("editor");
        await ctx.loadScene(res.first_scene_id);
      }
      ctx.toast(
        `Importiert: ${res.chapters} Kapitel, ${res.scenes} Szenen`,
        "ok"
      );
    } catch (e) {
      ctx.toast(`Import fehlgeschlagen: ${e}`, "error");
    }
  };

  document.querySelectorAll<HTMLButtonElement>(".dl-res-btn").forEach((btn) => {
    btn.onclick = async () => {
      const kind = btn.dataset.res!;
      const targetId = btn.dataset.target!;
      const prog = $("settings-progress");
      const bar = $<HTMLDivElement>("settings-progress-bar");
      const status = $("settings-status");
      prog.classList.remove("hidden");
      bar.style.width = "0%";
      status.textContent = `Lade Ressource (${kind}) herunter …`;
      const onProgress = new Channel<number>();
      onProgress.onmessage = (p) => {
        bar.style.width = `${Math.round(p * 100)}%`;
        status.textContent = `Download (${kind}): ${Math.round(p * 100)}%`;
      };
      try {
        const installedPath = await invoke<string>("download_resource", { kind, onProgress });
        $<HTMLInputElement>(targetId).value = installedPath;
        status.textContent = `Heruntergeladen & eingetragen: ${installedPath}`;
        ctx.toast(`Ressource installiert`, "ok");
      } catch (e) {
        status.textContent = `Download-Fehler: ${e}`;
        ctx.toast(`Download fehlgeschlagen: ${e}`, "error");
      } finally {
        prog.classList.add("hidden");
      }
    };
  });
}

// ---------- 6. Buchsatz-Export-Optionen, ZIP-Backup & Git-Integration ----------

export function getExportOptions() {
  return {
    page_format: $<HTMLSelectElement>("exp-page-format").value,
    font_family: $<HTMLSelectElement>("exp-font").value,
    font_size: parseFloat($<HTMLInputElement>("exp-font-size").value) || 11.0,
    include_toc: $<HTMLInputElement>("exp-toc").checked,
    include_header_footer: $<HTMLInputElement>("exp-header-footer").checked,
    author: $<HTMLInputElement>("exp-author").value.trim(),
    cover_image_path: $<HTMLInputElement>("exp-cover").value.trim(),
  };
}

export async function refreshGitStatus() {
  const box = $("git-status-box");
  const initWrap = $("git-init-wrap");
  const controls = $("git-controls");
  const logBox = $("git-log-list");
  try {
    const st = await invoke<{
      git_available: boolean;
      is_repo: boolean;
      branch: string;
      changed_files: string[];
    }>("git_status");
    if (!st.git_available) {
      box.textContent = "Git ist auf diesem System nicht installiert.";
      initWrap.classList.add("hidden");
      controls.classList.add("hidden");
      return;
    }
    if (!st.is_repo) {
      box.textContent = "Projektordner ist noch kein Git-Repository.";
      initWrap.classList.remove("hidden");
      controls.classList.add("hidden");
      return;
    }
    initWrap.classList.add("hidden");
    controls.classList.remove("hidden");
    box.textContent = `Branch: ${st.branch} · ${st.changed_files.length} geänderte Datei(en)`;
    try {
      const commits = await invoke<{ hash: string; date: string; message: string }[]>("git_log");
      logBox.innerHTML = commits.length
        ? commits
            .slice(0, 6)
            .map(
              (c) =>
                `<div class="finding info"><code>${esc(c.hash)}</code> (${esc(c.date)}) – ${esc(c.message)}</div>`
            )
            .join("")
        : `<p class="hint">Noch keine Commits.</p>`;
    } catch {
      logBox.innerHTML = `<p class="hint">Noch keine Commits.</p>`;
    }
  } catch (e) {
    box.textContent = `Git-Status: ${e}`;
  }
}

export function initBackupAndGit(ctx: FeatureContext) {
  $("exp-pick-cover").onclick = async () => {
    const path = await invoke<string | null>("pick_file", {
      title: "Buchcover-Bild wählen (.png, .jpg, .webp)",
      extensions: ["png", "jpg", "jpeg", "webp"],
    });
    if (path) $<HTMLInputElement>("exp-cover").value = path;
  };

  $("btn-backup-zip").onclick = async () => {
    const work = ctx.getWork();
    if (!work) return ctx.toast("Kein Projekt geöffnet.", "warn");
    const safeTitle = work.title.replace(/[^\p{L}\p{N}_-]+/gu, "_") || "projekt";
    const date = new Date().toISOString().slice(0, 10);
    const destPath = await invoke<string | null>("pick_save_file", {
      title: "ZIP-Backup speichern",
      defaultName: `${safeTitle}-backup-${date}.zip`,
      extension: "zip",
    });
    if (!destPath) return;
    try {
      const count = await invoke<number>("backup_project_zip", { destPath });
      ctx.toast(`ZIP-Backup erstellt (${count} Dateien gesichert)`, "ok");
    } catch (e) {
      ctx.toast(`Backup fehlgeschlagen: ${e}`, "error");
    }
  };

  $("btn-git-init").onclick = async () => {
    try {
      await invoke("git_init");
      await refreshGitStatus();
      ctx.toast("Git-Repository initialisiert", "ok");
    } catch (e) {
      ctx.toast(`Git-Init fehlgeschlagen: ${e}`, "error");
    }
  };

  $("btn-git-commit").onclick = async () => {
    const msg = $<HTMLInputElement>("git-commit-msg").value.trim();
    if (!msg) return ctx.toast("Bitte eine Commit-Nachricht eingeben.", "warn");
    try {
      await invoke("git_commit", { message: msg });
      $<HTMLInputElement>("git-commit-msg").value = "";
      await refreshGitStatus();
      ctx.toast("Commit erstellt", "ok");
    } catch (e) {
      ctx.toast(`Commit fehlgeschlagen: ${e}`, "error");
    }
  };

  $("btn-git-pull").onclick = async () => {
    try {
      const out = await invoke<string>("git_pull");
      await ctx.refreshStructure();
      await refreshGitStatus();
      ctx.toast(out || "Git Pull abgeschlossen", "ok");
    } catch (e) {
      ctx.toast(`Git Pull fehlgeschlagen: ${e}`, "error");
    }
  };

  $("btn-git-push").onclick = async () => {
    try {
      const out = await invoke<string>("git_push");
      await refreshGitStatus();
      ctx.toast(out || "Git Push abgeschlossen", "ok");
    } catch (e) {
      ctx.toast(`Git Push fehlgeschlagen: ${e}`, "error");
    }
  };

  $("btn-git-refresh").onclick = refreshGitStatus;
}

// ---------- 7. Automatische Erkennung (Figuren, Glossar, Timeline) & Struktur-Berater ----------

interface DetectedCharacter {
  name: string;
  mentions: number;
  first_appearance: { chapter_id: string; scene_id: string };
  scenes: { chapter_id: string; scene_id: string }[];
  sample_context: string;
  already_exists: boolean;
}

interface DetectedGlossaryTerm {
  term: string;
  suggested_definition: string;
  count: number;
  occurrences: { chapter_id: string; scene_id: string }[];
  already_exists: boolean;
}

interface DetectedTimelineEvent {
  title: string;
  time_marker: string;
  description: string;
  scene_ref: { chapter_id: string; scene_id: string };
  already_exists: boolean;
}

interface AutoWorldReport {
  characters: DetectedCharacter[];
  glossary: DetectedGlossaryTerm[];
  timeline: DetectedTimelineEvent[];
}

interface StructureSuggestion {
  category: string;
  severity: "info" | "warning" | "error";
  title: string;
  detail: string;
  recommendation: string;
  scene_ref: { chapter_id: string; scene_id: string } | null;
}

const CATEGORY_LABELS: Record<string, string> = {
  balance: "Drei-Akt-Balance",
  pacing: "Pacing",
  dialogue: "Dialog-Anteil",
  arcs: "Figuren-Bögen",
  completeness: "Vollständigkeit",
};

function renderStructureSuggestionsInto(
  target: HTMLElement,
  suggestions: StructureSuggestion[],
  ctx: FeatureContext,
  closable: boolean
) {
  target.classList.remove("hidden");
  target.innerHTML = "";

  const head = document.createElement("div");
  head.className = "sub-box-head";
  head.innerHTML = `<strong>🧭 Strukturverbesserungen (${suggestions.length})</strong>`;
  if (closable) {
    const closeBtn = document.createElement("button");
    closeBtn.className = "btn tiny";
    closeBtn.textContent = "Schließen";
    closeBtn.onclick = () => target.classList.add("hidden");
    head.appendChild(closeBtn);
  }
  target.appendChild(head);

  if (suggestions.length === 0) {
    const ok = document.createElement("div");
    ok.className = "finding info";
    ok.textContent = "Keine strukturellen Auffälligkeiten gefunden – dein Werk ist gut ausbalanciert!";
    target.appendChild(ok);
    return;
  }

  for (const s of suggestions) {
    const card = document.createElement("div");
    card.className = `finding ${s.severity}${s.scene_ref ? " clickable" : ""}`;
    const cat = CATEGORY_LABELS[s.category] || s.category;
    card.innerHTML = `
      <div><span class="badge">${esc(cat)}</span> <strong>${esc(s.title)}</strong></div>
      <div class="hint" style="margin-top:0.2rem">${esc(s.detail)}</div>
      <div style="margin-top:0.2rem">→ ${esc(s.recommendation)}</div>
    `;
    if (s.scene_ref) {
      const sid = s.scene_ref.scene_id;
      card.title = "Klicken, um direkt zur Szene zu springen";
      card.onclick = () => {
        ctx.switchView("editor");
        ctx.loadScene(sid);
      };
    }
    target.appendChild(card);
  }
}

export function initAutoWorldAndStructureAdvisor(ctx: FeatureContext) {
  // 1. Automatische Figurenerkennung (Tab Figuren)
  $("btn-auto-characters").onclick = async () => {
    if (!ctx.getWork()) return ctx.toast("Kein Projekt geöffnet.", "warn");
    if (ctx.isDirty()) await ctx.saveCurrentScene(true);
    const box = $("auto-chars-preview");
    box.classList.remove("hidden");
    box.innerHTML = `<p class="hint">Analysiere alle Szenen auf Figuren …</p>`;
    try {
      const report = await invoke<AutoWorldReport>("auto_detect_world");
      const items = report.characters;
      if (items.length === 0) {
        box.innerHTML = `<p class="hint">Keine neuen Figuren im Text erkannt.</p>`;
        return;
      }
      box.innerHTML = `
        <div class="sub-box-head">
          <strong>Erkannte Figuren (${items.length}) – Manuelle Profile bleiben unverändert</strong>
          <button type="button" id="close-auto-chars" class="btn tiny">Schließen</button>
        </div>
        <div class="panel-body" style="max-height:200px; overflow-y:auto; margin-bottom:0.5rem">
          ${items
            .map(
              (c, idx) => `
              <label class="row" style="font-size:0.82rem; align-items:flex-start">
                <input type="checkbox" class="ac-chk" data-idx="${idx}" checked />
                <span>
                  <strong>${esc(c.name)}</strong> (${c.mentions}× in ${c.scenes.length} Szene(n))
                  ${c.already_exists ? `<span class="badge">bereits vorhanden – Szenen aktualisieren</span>` : `<span class="badge">neu</span>`}
                  <br/><span class="hint">${esc(c.sample_context)}</span>
                </span>
              </label>`
            )
            .join("")}
        </div>
        <div class="btn-row">
          <button type="button" id="apply-auto-chars" class="btn primary small">✓ Auswahl übernehmen</button>
        </div>
      `;
      $("close-auto-chars").onclick = () => box.classList.add("hidden");
      $("apply-auto-chars").onclick = async () => {
        const selected: DetectedCharacter[] = [];
        box.querySelectorAll<HTMLInputElement>(".ac-chk:checked").forEach((chk) => {
          selected.push(items[parseInt(chk.dataset.idx!, 10)]);
        });
        const res = await invoke<{ added: number; updated_scenes: number }>(
          "apply_auto_characters",
          { detected: selected }
        );
        box.classList.add("hidden");
        await ctx.refreshStructure();
        ctx.refreshWorldViews();
        ctx.toast(
          `${res.added} neue Figur(en) angelegt, ${res.updated_scenes} Szenen-Anwesenheiten ergänzt`,
          "ok"
        );
      };
    } catch (e) {
      box.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
    }
  };

  // 2. Automatisches Glossar (Tab Glossar)
  $("btn-auto-glossary").onclick = async () => {
    if (!ctx.getWork()) return ctx.toast("Kein Projekt geöffnet.", "warn");
    if (ctx.isDirty()) await ctx.saveCurrentScene(true);
    const box = $("auto-gloss-preview");
    box.classList.remove("hidden");
    box.innerHTML = `<p class="hint">Suche nach wiederkehrenden Welt- &amp; Fachbegriffen …</p>`;
    try {
      const report = await invoke<AutoWorldReport>("auto_detect_world");
      const items = report.glossary;
      if (items.length === 0) {
        box.innerHTML = `<p class="hint">Keine Glossar-Kandidaten gefunden (Tipp: markiere Fachbegriffe *kursiv* oder nutze sie mehrfach).</p>`;
        return;
      }
      box.innerHTML = `
        <div class="sub-box-head">
          <strong>Erkannte Glossar-Begriffe (${items.length}) – Manuelle Einträge bleiben erhalten</strong>
          <button type="button" id="close-auto-gloss" class="btn tiny">Schließen</button>
        </div>
        <div class="panel-body" style="max-height:200px; overflow-y:auto; margin-bottom:0.5rem">
          ${items
            .map(
              (g, idx) => `
              <label class="row" style="font-size:0.82rem; align-items:flex-start">
                <input type="checkbox" class="ag-chk" data-idx="${idx}" ${g.already_exists ? "" : "checked"} />
                <span>
                  <strong>${esc(g.term)}</strong> (${g.count}×)
                  ${g.already_exists ? `<span class="badge">vorhanden</span>` : `<span class="badge">neu</span>`}
                  <br/><span class="hint">${esc(g.suggested_definition)}</span>
                </span>
              </label>`
            )
            .join("")}
        </div>
        <div class="btn-row">
          <button type="button" id="apply-auto-gloss" class="btn primary small">✓ Auswahl übernehmen</button>
        </div>
      `;
      $("close-auto-gloss").onclick = () => box.classList.add("hidden");
      $("apply-auto-gloss").onclick = async () => {
        const selected: DetectedGlossaryTerm[] = [];
        box.querySelectorAll<HTMLInputElement>(".ag-chk:checked").forEach((chk) => {
          selected.push(items[parseInt(chk.dataset.idx!, 10)]);
        });
        const added = await invoke<number>("apply_auto_glossary", { detected: selected });
        box.classList.add("hidden");
        await ctx.refreshStructure();
        ctx.refreshWorldViews();
        ctx.toast(`${added} neue Glossar-Einträge übernommen`, "ok");
      };
    } catch (e) {
      box.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
    }
  };

  // 3. Automatische Timeline (Tab Timeline)
  $("btn-auto-timeline").onclick = async () => {
    if (!ctx.getWork()) return ctx.toast("Kein Projekt geöffnet.", "warn");
    if (ctx.isDirty()) await ctx.saveCurrentScene(true);
    const box = $("auto-tl-preview");
    box.classList.remove("hidden");
    box.innerHTML = `<p class="hint">Extrahiere Zeitmarker &amp; Ereignisse aus allen Szenen …</p>`;
    try {
      const report = await invoke<AutoWorldReport>("auto_detect_world");
      const items = report.timeline;
      if (items.length === 0) {
        box.innerHTML = `<p class="hint">Keine Zeitangaben erkannt (z. B. „Tag 1“, „Am nächsten Morgen“, Jahreszahlen oder Szenen-Zeitmarker).</p>`;
        return;
      }
      box.innerHTML = `
        <div class="sub-box-head">
          <strong>Erkannte Timeline-Ereignisse (${items.length}) – Manuelle Einträge bleiben erhalten</strong>
          <button type="button" id="close-auto-tl" class="btn tiny">Schließen</button>
        </div>
        <div class="panel-body" style="max-height:200px; overflow-y:auto; margin-bottom:0.5rem">
          ${items
            .map(
              (ev, idx) => `
              <label class="row" style="font-size:0.82rem; align-items:flex-start">
                <input type="checkbox" class="at-chk" data-idx="${idx}" ${ev.already_exists ? "" : "checked"} />
                <span>
                  <span class="badge">${esc(ev.time_marker)}</span> <strong>${esc(ev.title)}</strong>
                  ${ev.already_exists ? `<span class="badge">vorhanden</span>` : `<span class="badge">neu</span>`}
                  <br/><span class="hint">${esc(ev.description)}</span>
                </span>
              </label>`
            )
            .join("")}
        </div>
        <div class="btn-row">
          <button type="button" id="apply-auto-tl" class="btn primary small">✓ Auswahl übernehmen</button>
        </div>
      `;
      $("close-auto-tl").onclick = () => box.classList.add("hidden");
      $("apply-auto-tl").onclick = async () => {
        const selected: DetectedTimelineEvent[] = [];
        box.querySelectorAll<HTMLInputElement>(".at-chk:checked").forEach((chk) => {
          selected.push(items[parseInt(chk.dataset.idx!, 10)]);
        });
        const added = await invoke<number>("apply_auto_timeline", { detected: selected });
        box.classList.add("hidden");
        await ctx.refreshStructure();
        ctx.refreshWorldViews();
        ctx.toast(`${added} Timeline-Ereignis(se) erstellt`, "ok");
      };
    } catch (e) {
      box.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
    }
  };

  // 4. Ein-Klick Auto-Welt-Scan (Figuren + Glossar + Timeline zusammen im Analyse-Panel)
  $("btn-auto-world-all").onclick = async () => {
    if (!ctx.getWork()) return ctx.toast("Kein Projekt geöffnet.", "warn");
    if (ctx.isDirty()) await ctx.saveCurrentScene(true);
    const out = $("analysis-output");
    out.innerHTML = `<p class="hint">Scanne gesamtes Werk nach Figuren, Glossar &amp; Timeline …</p>`;
    try {
      const report = await invoke<AutoWorldReport>("auto_detect_world");
      const newChars = report.characters.filter((c) => !c.already_exists);
      const newGloss = report.glossary.filter((g) => !g.already_exists);
      const newTl = report.timeline.filter((t) => !t.already_exists);
      out.innerHTML = `
        <div class="finding info">
          <strong>Auto-Welt-Scan abgeschlossen:</strong><br/>
          • Figuren: ${report.characters.length} erkannt (${newChars.length} neu)<br/>
          • Glossar: ${report.glossary.length} erkannt (${newGloss.length} neu)<br/>
          • Timeline: ${report.timeline.length} erkannt (${newTl.length} neu)
        </div>
        <div class="btn-row wrap">
          <button id="btn-apply-world-all" class="btn primary small">✓ Alle neuen Einträge übernehmen</button>
        </div>
      `;
      $("btn-apply-world-all").onclick = async () => {
        const cRes = await invoke<{ added: number; updated_scenes: number }>(
          "apply_auto_characters",
          { detected: report.characters }
        );
        const gAdded = await invoke<number>("apply_auto_glossary", { detected: newGloss });
        const tAdded = await invoke<number>("apply_auto_timeline", { detected: newTl });
        await ctx.refreshStructure();
        ctx.refreshWorldViews();
        ctx.toast(
          `Übernommen: +${cRes.added} Figuren, +${gAdded} Glossar, +${tAdded} Timeline`,
          "ok"
        );
      };
    } catch (e) {
      out.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
    }
  };

  // 5. Automatische Strukturverbesserungen (Analyse-Panel + Corkboard)
  const runStructureAdvice = async (targetId: string, closable: boolean) => {
    if (!ctx.getWork()) return ctx.toast("Kein Projekt geöffnet.", "warn");
    if (ctx.isDirty()) await ctx.saveCurrentScene(true);
    const target = $(targetId);
    target.classList.remove("hidden");
    target.innerHTML = `<p class="hint">Analysiere Werkstruktur, Pacing &amp; Akt-Balance …</p>`;
    try {
      const suggestions = await invoke<StructureSuggestion[]>("structure_suggestions");
      renderStructureSuggestionsInto(target, suggestions, ctx, closable);
    } catch (e) {
      target.innerHTML = `<div class="finding error">${esc(String(e))}</div>`;
    }
  };

  $("btn-structure-advice").onclick = () => runStructureAdvice("analysis-output", false);
  $("btn-corkboard-advice").onclick = () => runStructureAdvice("corkboard-advice-box", true);
}
