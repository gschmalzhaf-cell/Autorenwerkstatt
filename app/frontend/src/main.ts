import { invoke, Channel } from "@tauri-apps/api/core";
import "./style.css";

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
}

function applyTheme(dark: boolean) {
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}
function applyFocus(focus: boolean) {
  document.getElementById("app")!.classList.toggle("focus-mode", focus);
}

async function loadAndApplyUiSettings() {
  try {
    const s = await invoke<AppSettings>("get_settings");
    applyTheme(s.dark_mode);
    applyFocus(s.focus_mode);
    (document.getElementById("set-api-key") as HTMLInputElement).value = s.mistral_api_key;
    (document.getElementById("set-model") as HTMLInputElement).value = s.mistral_model;
    (document.getElementById("set-local") as HTMLInputElement).checked = s.use_local;
    (document.getElementById("set-model-file") as HTMLInputElement).value = s.local_model_file;
    (document.getElementById("set-autodl") as HTMLInputElement).checked = s.auto_download_model;
    (document.getElementById("set-gpu") as HTMLInputElement).value = String(s.n_gpu_layers);
    (document.getElementById("set-dict") as HTMLInputElement).value = s.dict_path;
    (document.getElementById("set-thes") as HTMLInputElement).value = s.thesaurus_path;
    (document.getElementById("set-rules") as HTMLInputElement).value = s.nlprule_rules_path;
    (document.getElementById("set-tok") as HTMLInputElement).value = s.nlprule_tokenizer_path;
    (document.getElementById("set-goal") as HTMLInputElement).value = String(s.daily_word_goal);
    (document.getElementById("set-dark") as HTMLInputElement).checked = s.dark_mode;
  } catch (e) {
    console.warn("Settings laden fehlgeschlagen:", e);
  }
}

async function applySettingsOneClick() {
  const val = (id: string) => (document.getElementById(id) as HTMLInputElement).value;
  const checked = (id: string) => (document.getElementById(id) as HTMLInputElement).checked;
  const settings: AppSettings = {
    mistral_api_key: val("set-api-key"),
    mistral_model: val("set-model") || "mistral-small-latest",
    use_local: checked("set-local"),
    local_model_file: val("set-model-file"),
    auto_download_model: checked("set-autodl"),
    n_gpu_layers: parseInt(val("set-gpu"), 10) || 0,
    routing: {
      punctuation_review: "local",
      dialogue_attribution: "local",
      style_feedback: "mistral",
      character_extraction: "mistral",
      glossary_extraction: "mistral",
    },
    dict_path: val("set-dict"),
    thesaurus_path: val("set-thes"),
    nlprule_rules_path: val("set-rules"),
    nlprule_tokenizer_path: val("set-tok"),
    dark_mode: checked("set-dark"),
    focus_mode: document.getElementById("app")!.classList.contains("focus-mode"),
    daily_word_goal: parseInt(val("set-goal"), 10) || 500,
  };
  applyTheme(settings.dark_mode);
  const progress = document.getElementById("settings-progress")!;
  const bar = document.getElementById("settings-progress-bar") as HTMLDivElement;
  const status = document.getElementById("settings-status")!;
  progress.classList.remove("hidden");
  status.textContent = "Wird übernommen …";
  const onProgress = new Channel<number>();
  onProgress.onmessage = (p) => {
    bar.style.width = `${Math.round(p * 100)}%`;
  };
  try {
    const summary = await invoke<string>("apply_settings", { settings, onProgress });
    status.textContent = summary;
  } catch (e) {
    status.textContent = `Fehler: ${e}`;
  } finally {
    progress.classList.add("hidden");
  }
}

interface SceneMeta {
  id: string;
  title: string;
  status: string;
  text?: string;
}
interface ChapterMeta {
  id: string;
  number: number;
  title: string;
  scenes: SceneMeta[];
}
interface PartMeta {
  id: string;
  title: string;
  chapters: ChapterMeta[];
}
interface WorkMeta {
  title: string;
  parts: PartMeta[];
}

let currentSceneId: string | null = null;

const structureEl = document.getElementById("structure")!;
const editorEl = document.getElementById("editor") as HTMLTextAreaElement;
const sceneTitleEl = document.getElementById("scene-title")!;
const wordCountEl = document.getElementById("word-count")!;
const panelEl = document.getElementById("panel-content")!;

async function openProject() {
  const path = (document.getElementById("project-path") as HTMLInputElement).value;
  if (!path) return;
  try {
    const title = await invoke<string>("open_project", { path });
    document.title = `Autorenwerkstatt – ${title}`;
    await loadStructure();
  } catch (e) {
    panelEl.innerHTML = `<p class="finding error">${e}</p>`;
  }
}

async function loadStructure() {
  const work = await invoke<WorkMeta>("get_structure");
  structureEl.innerHTML = "";
  const root = document.createElement("div");
  root.innerHTML = `<strong>${work.title}</strong>`;
  for (const part of work.parts) {
    const partUl = document.createElement("ul");
    partUl.innerHTML = `<li>${part.title}</li>`;
    const chUl = document.createElement("ul");
    for (const ch of part.chapters) {
      const chLi = document.createElement("li");
      chLi.textContent = `Kapitel ${ch.number}: ${ch.title}`;
      const scUl = document.createElement("ul");
      for (const sc of ch.scenes) {
        const li = document.createElement("li");
        li.textContent = sc.title || "(ohne Titel)";
        li.className = `status-${sc.status}`;
        li.onclick = () => loadScene(sc.id);
        scUl.appendChild(li);
      }
      chLi.appendChild(scUl);
      chUl.appendChild(chLi);
    }
    partUl.appendChild(chUl);
    root.appendChild(partUl);
  }
  structureEl.appendChild(root);
}

async function loadScene(id: string) {
  const scene = await invoke<SceneMeta & { text: string }>("get_scene", { sceneId: id });
  currentSceneId = id;
  sceneTitleEl.textContent = scene.title;
  editorEl.value = scene.text;
  updateWordCount();
}

function updateWordCount() {
  const words = editorEl.value.trim().split(/\s+/).filter(Boolean).length;
  wordCountEl.textContent = `${words} Wörter`;
}

async function saveScene() {
  if (!currentSceneId) return;
  const scene = await invoke<SceneMeta & { text: string }>("get_scene", {
    sceneId: currentSceneId,
  });
  scene.text = editorEl.value;
  const count = await invoke<number>("save_scene", { scene });
  wordCountEl.textContent = `${count} Wörter (gespeichert)`;
}

async function analyze() {
  if (!currentSceneId) return;
  const report = await invoke<any>("analyze_scene", { sceneId: currentSceneId });
  panelEl.innerHTML = `
    <h2>Stil</h2>
    <p>Ø Satzlänge: ${report.style.avg_sentence_len} Wörter · ${report.style.sentence_count} Sätze</p>
    <p>Füllwörter: ${report.style.filler_hits.map((f: any) => `${f[0]} (${f[1]})`).join(", ") || "keine"}</p>
    <h2>Rede</h2>
    <p>${report.dialogue_spans.length} Rede-Spannen, ${report.unclosed_quotes.length} ungeschlossene Anführungszeichen</p>
    <h2>Satzeichen</h2>
    ${report.punctuation_issues.map((i: any) => `<p class="finding warning">${i.message}</p>`).join("") || "<p>Keine Auffälligkeiten.</p>"}
  `;
}

async function continuity() {
  const findings = await invoke<any[]>("continuity_report");
  panelEl.innerHTML = `<h2>Kontinuität</h2>` + (findings.length
    ? findings.map((f) => `<p class="finding ${f.severity}">${f.message}</p>`).join("")
    : "<p>Keine Befunde.</p>");
}

document.getElementById("open-project")!.onclick = openProject;
document.getElementById("save-scene")!.onclick = saveScene;
document.getElementById("analyze")!.onclick = analyze;
document.getElementById("continuity")!.onclick = continuity;
document.getElementById("open-settings")!.onclick = () => {
  document.getElementById("settings-modal")!.classList.remove("hidden");
  loadAndApplyUiSettings();
};
document.getElementById("close-settings")!.onclick = () => {
  document.getElementById("settings-modal")!.classList.add("hidden");
};
document.getElementById("apply-settings")!.onclick = applySettingsOneClick;
document.getElementById("toggle-theme")!.onclick = async () => {
  const dark = document.documentElement.dataset.theme !== "light";
  applyTheme(!dark);
  const s = await invoke<AppSettings>("get_settings");
  s.dark_mode = !dark;
  await invoke("apply_settings", { settings: s, onProgress: new Channel<number>() });
};
document.getElementById("toggle-focus")!.onclick = () => {
  applyFocus(!document.getElementById("app")!.classList.contains("focus-mode"));
};
editorEl.oninput = updateWordCount;
loadAndApplyUiSettings();
