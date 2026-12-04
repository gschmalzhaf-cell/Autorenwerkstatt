import { invoke } from "@tauri-apps/api/core";
import "./style.css";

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
editorEl.oninput = updateWordCount;
