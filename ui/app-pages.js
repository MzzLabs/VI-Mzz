/* VI Mzz Launcher — pages, précompilation, télémétrie, moniteurs, démarrage. */

/* ---------- Trophées ---------- */

let trophiesView = null;
let trophiesSlot = "";
let trophiesFilter = "all";
let trophiesSecrets = false;
let trophiesRefreshTimer = null;
let trophiesViewRequest = 0;

const TROPHY_GRADES = ["platinum", "gold", "silver", "bronze"];
const TROPHY_GRADE_LABEL = { platinum: "Platine", gold: "Or", silver: "Argent", bronze: "Bronze" };

function saveReference(save) {
  return save?.path?.split(/[\\/]/).slice(0, -2).join("\\") || "";
}

function trophyCup(grade, className = "trophy-cup") {
  return `<svg class="${className} ${grade}" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 3h10v2h3v3a4 4 0 0 1-4 4h-1a5 5 0 0 1-2 2.8V17h4v2H7v-2h4v-2.2A5 5 0 0 1 9 12H8a4 4 0 0 1-4-4V5h3V3Zm0 4H6v1a2 2 0 0 0 2 2h.1A6 6 0 0 1 8 7Zm10 0h-1a6 6 0 0 1-.1 2H17a2 2 0 0 0 2-2V7Z"/></svg>`;
}

function trophyLock() {
  return `<svg class="trophy-lock" viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="10" width="14" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/></svg>`;
}

function trophyDate(ts) {
  if (!ts) return "";
  const date = new Date(Number(ts) * 1000);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleDateString("fr-FR", { day: "2-digit", month: "short", year: "numeric" });
}

function trophyDateTime(ts) {
  if (!ts) return "";
  const date = new Date(Number(ts) * 1000);
  if (Number.isNaN(date.getTime())) return "";
  const day = date.toLocaleDateString("fr-FR", { day: "2-digit", month: "short", year: "numeric" });
  const time = date.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
  return `${day} · ${time}`;
}

function trophyDuration(seconds) {
  const total = Math.max(0, Math.floor(Number(seconds) || 0));
  return `${Math.floor(total / 3600)} h ${String(Math.floor((total % 3600) / 60)).padStart(2, "0")} min`;
}

function trophyPercent(value) {
  const number = Number(value);
  if (!Number.isFinite(number)) return "—";
  return `${number.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} %`;
}

function trophyNumber(value) {
  const number = Number(value);
  return Number.isFinite(number) ? number.toLocaleString("fr-FR", { maximumFractionDigits: 0 }) : "—";
}

function trophyStateLabel(row) {
  if (row.state === "obtained") return row.deduced ? "Obtenu · déduit" : "Obtenu";
  if (row.state === "locked") return "Verrouillé";
  if (row.state === "partial") return "En cours";
  return "Données insuffisantes";
}

function trophyGradeSummary(counts) {
  return TROPHY_GRADES.map((grade) => {
    const item = counts?.by_grade?.[grade] || { obtained: 0, total: 0 };
    return `<span class="trophy-grade ${grade}">${trophyCup(grade, "trophy-cup small")}<b>${TROPHY_GRADE_LABEL[grade]}</b><em>${item.obtained}/${item.total}</em></span>`;
  }).join("");
}

let homeProgress = null;
let homeProgressRequest = 0;

function renderRuntimeSave() {
  $("rt-save").textContent = homeProgress?.save?.slot ||
    (saves?.files ? t("runtime.savesDetected") : t("home.noReadableSave"));
}

function renderHomeProgress() {
  const view = homeProgress;
  const save = view?.save;
  const stats = view?.stats;
  const available = Boolean(view?.available && save);
  $("home-progress-empty").hidden = available;
  $("home-progress-data").hidden = !available;
  $("home-save-slot").textContent = save?.slot || t("home.noReadableSave");
  $("home-save-title").textContent = save?.title || "";
  $("home-save-title").hidden = !save?.title;
  renderRuntimeSave();
  if (!available) return;

  $("home-trophy-count").textContent = [view.counts.obtained, view.counts.total].map(trophyNumber).join(" / ");
  $("home-story").textContent = stats.story_percent == null ? "—" : trophyPercent(stats.story_percent);
  $("home-overall").textContent = stats.overall_percent == null ? "—" : trophyPercent(stats.overall_percent);
  const meter = $("home-overall-bar");
  meter.hidden = stats.overall_percent == null;
  meter.value = boundedPercent(stats.overall_percent);
  meter.setAttribute("aria-label", t("home.overall"));

  const date = $("home-save-date");
  date.textContent = trophyDateTime(save.saved_unix);
  if (save.saved_unix) date.dateTime = new Date(save.saved_unix * 1000).toISOString();
  else date.removeAttribute("datetime");
  $("home-playtime").hidden = stats.playtime_s == null;
  $("home-playtime").textContent = stats.playtime_s == null ? "" :
    t("home.playtimeValue", { time: trophyDuration(stats.playtime_s) });
}

async function refreshHomeProgress() {
  const request = ++homeProgressRequest;
  const result = await invoke("home_trophies").catch(() => null);
  if (request !== homeProgressRequest) return;
  homeProgress = result;
  renderHomeProgress();
}

function boundedPercent(value) {
  return Math.min(100, Math.max(0, Number(value) || 0));
}

function renderTrophies() {
  const view = trophiesView;
  renderStory(view);
  const list = $("trophies-list");
  if (!list) return;
  const additions = $("trophies-additional-list");
  additions.replaceChildren(...(view?.additional_rewards || []).map(pack => {
    const row = document.createElement("p");
    const name = pack.id === "ultimate" ? "Ultimate Edition" : "Vintage Vice City Pack";
    row.textContent = name + " · " + pack.obtained + " / " + pack.total + " acquisitions confirmées";
    return row;
  }));
  if (!view?.available) {
    $("trophies-profile").textContent = view?.message || "Aucune sauvegarde lisible.";
    $("trophies-count").textContent = "—";
    $("trophies-percent").textContent = "—";
    $("trophies-global-bar").style.width = "0%";
    $("trophies-grades").innerHTML = "";
    $("trophies-playtime").textContent = "Non disponible";
    $("trophies-story-progress").textContent = "—";
    $("trophies-completion").textContent = "—";
    $("trophies-story").textContent = "—";
    $("trophies-missions").textContent = "";
    $("trophies-completion-summary").textContent = "—";
    $("trophies-completion-list").innerHTML = "";
    $("trophies-slot").replaceChildren();
    list.innerHTML = `<div class="trophies-empty"><b>Sauvegarde indisponible</b><span>${escapeHtml(view?.message || "Aucune sauvegarde GTA VI lisible pour ce profil.")}</span></div>`;
    $("trophies-note").textContent = "Lecture seule : les fichiers de sauvegarde ne sont jamais modifiés.";
    return;
  }

  const save = view.save;
  const counts = view.counts || {};
  const stats = view.stats || {};
  $("trophies-profile").textContent = `Profil ${view.profile} · ${save.autosave ? "sauvegarde automatique" : "sauvegarde manuelle"} · ${save.slot}`;
  $("trophies-count").textContent = `${trophyNumber(counts.obtained)} / ${trophyNumber(counts.total)}`;
  $("trophies-percent").textContent = `obtenus · ${trophyPercent(counts.percent)}`;
  $("trophies-global-bar").style.width = `${boundedPercent(counts.percent)}%`;
  $("trophies-grades").innerHTML = trophyGradeSummary(counts);
  $("trophies-playtime").textContent = stats.playtime_s != null
    ? trophyDuration(stats.playtime_s)
    : "Non disponible";
  $("trophies-playtime").title = stats.detailed
    ? "Temps de jeu total inscrit dans la sauvegarde (statistiques du jeu)."
    : "Statistiques détaillées indisponibles : la clé locale de lecture n’est pas présente.";
  $("trophies-story-progress").textContent = stats.story_percent != null ? trophyPercent(stats.story_percent) : "—";
  $("trophies-story-progress").title = "Progression narrative de la campagne.";
  $("trophies-completion").textContent = stats.overall_percent != null ? trophyPercent(stats.overall_percent) : "—";
  $("trophies-completion").title = "Complétion globale du jeu, calculée sur les 35 objectifs à 100 %.";
  $("trophies-story").textContent = stats.chapter
    ? `Chapitre ${stats.chapter}${stats.mission ? ` · ${stats.mission}` : ""}`
    : (stats.mission || "Non disponible");
  $("trophies-missions").textContent = stats.missions_completed != null
    ? `${trophyNumber(stats.missions_completed)} missions d’histoire`
    : "";

  const slotSelect = $("trophies-slot");
  const slots = view.slots || [];
  slotSelect.replaceChildren(new Option("Dernière sauvegarde", ""), ...slots.map((item) => new Option(
    `${item.autosave ? "Auto" : "Manuelle"} · ${item.slot} · ${item.title} · ${trophyPercent(item.completion)} histoire · ${trophyDateTime(item.saved_unix)}`,
    saveReference(item)
  )));
  if (trophiesSlot && !slots.some(item => saveReference(item) === trophiesSlot)) trophiesSlot = "";
  slotSelect.value = trophiesSlot;


  const total = Number(counts.total) || 0;
  const obtained = Number(counts.obtained) || 0;
  const filterText = { all: `Tous ${total}`, obtained: `Obtenus ${obtained}`, todo: `À obtenir ${(counts.locked || 0) + (counts.partial || 0)}`, unknown: `Données insuffisantes ${counts.unknown || 0}` };
  document.querySelectorAll(".trophies-filter").forEach((button) => {
    const selected = button.dataset.filter === trophiesFilter;
    button.classList.toggle("on", selected);
    button.setAttribute("aria-pressed", String(selected));
    if (filterText[button.dataset.filter]) button.textContent = filterText[button.dataset.filter];
  });

  const normalize = value => String(value ?? "").normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const search = normalize($("trophies-search").value.trim());
  const grade = $("trophies-grade").value;
  const rows = (view.trophies || []).filter(row => {
    if (trophiesFilter === "obtained" && row.state !== "obtained") return false;
    if (trophiesFilter === "todo" && !["locked", "partial"].includes(row.state)) return false;
    if (trophiesFilter === "unknown" && row.state !== "unknown") return false;
    if (grade && row.grade !== grade) return false;
    const secret = row.hidden && row.state !== "obtained" && !trophiesSecrets;
    return !search || normalize(secret ? "Trophée secret" : row.name + " " + row.description).includes(search);
  });
  if (!rows.length) {
    list.innerHTML = `<div class="trophies-empty"><b>Aucun trophée dans ce filtre</b><span>Change de filtre ou actualise la sauvegarde.</span></div>`;
  } else {
    list.innerHTML = rows.map((row) => {
      const hidden = row.hidden && row.state !== "obtained" && !trophiesSecrets;
      const name = hidden ? "Trophée secret" : row.name;
      const description = hidden ? "Objectif masqué pour éviter les spoilers." : row.description;
      const date = row.state === "obtained"
        ? (row.detected_at ? `Détecté le ${trophyDate(row.detected_at)}` : "Détecté lors de la première synchronisation")
        : "";
      const progressValue = Number(row.value);
      const progressOf = Number(row.of);
      const progressWidth = row.unit === "percent"
        ? progressValue
        : (progressOf > 0 ? (progressValue / progressOf) * 100 : 0);
      const progressLabel = row.unit === "percent"
        ? trophyPercent(progressValue)
        : row.unit === "dollars"
          ? `${trophyNumber(progressValue)} $ / ${trophyNumber(progressOf)} $`
          : `${trophyNumber(progressValue)} / ${trophyNumber(progressOf)}`;
      const progress = !hidden && row.state !== "obtained" && row.value != null && row.of
        ? `<div class="trophy-progress"><i style="width:${boundedPercent(progressWidth)}%"></i></div><small class="trophy-progress-label">${progressLabel}</small>`
        : "";
      const reason = !hidden && row.state === "unknown" && row.reason ? `<small class="trophy-reason">${escapeHtml(row.reason)}</small>` : "";
      const lock = row.state === "locked" ? trophyLock() : "";
      const evidence = !hidden && row.evidence ? ` title="${escapeHtml(row.evidence)}"` : "";
      return `<div class="trophy-row ${row.state}${row.hidden ? " is-secret" : ""}">
        <span class="trophy-icon"${evidence}>${trophyCup(row.grade)}</span>
        <div class="trophy-copy">
          <div class="trophy-title"><b>${escapeHtml(name)}</b>${row.hidden && row.state !== "obtained" ? `<span class="trophy-secret-tag">${hidden ? "Secret" : "Secret révélé"}</span>` : ""}</div>
          <small class="trophy-desc">${escapeHtml(description)}</small>
          ${progress}
          ${reason}
        </div>
        <div class="trophy-side">
          <span class="trophy-state ${row.state}">${lock}${trophyStateLabel(row)}</span>
          ${date ? `<small class="trophy-date">${escapeHtml(date)}</small>` : ""}
        </div>
      </div>`;
    }).join("");
  }
  const completion = view.completion || [];
  const completionDone = completion.filter((line) => line.done).length;
  $("trophies-completion-summary").textContent = stats.overall_percent != null
    ? `${trophyPercent(stats.overall_percent)} · ${completionDone}/${completion.length} objectifs`
    : (completion.length ? `${completionDone}/${completion.length} objectifs` : "Non disponible");
  if (!completion.length) {
    $("trophies-completion-list").innerHTML = `<p class="trophies-empty"><b>Complétion détaillée indisponible</b><span>${escapeHtml(stats.detailed ? "La sauvegarde ne contient pas la checklist attendue." : "La clé locale de lecture n’est pas présente.")}</span></p>`;
  } else {
    const order = ["Histoire et tâches", "Exploration et activités", "Découverte"];
    const sections = [...new Set(completion.map((line) => line.section))].sort((a, b) => {
      const ia = order.indexOf(a);
      const ib = order.indexOf(b);
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
    });
    $("trophies-completion-list").innerHTML = sections.map((section) => {
      const lines = completion.filter((line) => line.section === section).map((line) => {
        const pct = line.percent != null
          ? Number(line.percent)
          : (line.value != null && line.of ? (Number(line.value) / Number(line.of)) * 100 : 0);
        const label = line.value != null && line.of != null
          ? line.unit === "dollars"
            ? `${trophyNumber(line.value)} $ / ${trophyNumber(line.of)} $`
            : `${trophyNumber(line.value)} / ${trophyNumber(line.of)}`
          : line.percent != null ? trophyPercent(line.percent) : "Non disponible";
        return `<div class="completion-line${line.done ? " done" : ""}">
          <span class="completion-label">${escapeHtml(line.label)}</span>
          <span class="completion-value">${label}</span>
          <div class="completion-bar" aria-hidden="true"><i style="width:${boundedPercent(pct)}%"></i></div>
        </div>`;
      }).join("");
      return `<div class="completion-section"><h3>${escapeHtml(section)}</h3>${lines}</div>`;
    }).join("");
  }
  $("trophies-note").textContent = `${view.message} Ctrl + Maj + F8 en jeu pour tester le bandeau sans obtenir de trophée sur les versions compatibles. Les trophées sont attribués sur preuve locale. Les récompenses anonymes restent indéterminées. Catalogue Save Garage (GPL-3.0), PSNProfiles et GamesRadar. Visuels Exophase. Sauvegardes en lecture seule.`;
}

let storyChapter = null;
let storySave = null;

function renderStory(view) {
  const chapters = $("story-chapters");
  const list = $("story-missions");
  const missions = (view?.missions || []).map((mission, index) => ({...mission, index}));
  const current = view?.stats?.chapter || 1;
  if (storySave !== view?.save?.sha256 || storyChapter == null) {
    storySave = view?.save?.sha256;
    storyChapter = current;
  }
  const main = missions.filter(item => !item.optional);
  const known = main.some(item => item.done != null);
  const played = main.filter(item => item.done === true).length;
  const next = main.find(item => item.chapter === current && item.done === false);
  const showTitles = $("story-secrets").checked;
  $("story-next").textContent = next && showTitles ? next.title : "Chapitre " + current;
  $("story-total").textContent = known ? played + " / " + main.length + " missions principales terminées" : "Progression des missions indisponible.";
  $("story-percent").textContent = view?.stats?.story_percent == null ? "" : trophyPercent(view.stats.story_percent);
  chapters.replaceChildren(...[1,2,3,4,5].map(chapter => {
    const rows = main.filter(item => item.chapter === chapter);
    const done = rows.filter(item => item.done === true).length;
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-pressed", String(chapter === storyChapter));
    button.className = "story-chapter";
    const title = document.createElement("b");
    title.textContent = "Chapitre " + chapter;
    const count = document.createElement("span");
    count.textContent = known ? done + " / " + rows.length : "—";
    const state = document.createElement("small");
    state.textContent = chapter === current ? "Chapitre actuel" : rows.length && done === rows.length ? "Terminé" : "";
    const meter = document.createElement("progress");
    meter.max = Math.max(1, rows.length);
    meter.value = done;
    meter.setAttribute("aria-label", title.textContent + " · missions terminées");
    button.append(title, count, state, meter);
    button.onclick = () => {
      storyChapter = chapter;
      renderStory(trophiesView);
      chapters.children[chapter - 1]?.focus();
    };
    return button;
  }));
  const rows = missions.filter(item => item.chapter === storyChapter);
  const chapterMain = rows.filter(item => !item.optional);
  const optional = rows.filter(item => item.optional);
  const done = items => items.filter(item => item.done === true).length;
  $("story-count").textContent = !known ? "" : chapterMain.length + " principales · " + done(chapterMain) +
    " terminées" + (optional.length ? " · " + done(optional) + " / " + optional.length + " secondaires terminées" : "");
  const filter = $("story-filter").value;
  const query = $("story-search").value.trim().toLocaleLowerCase();
  const titleOf = item => item.done === true || showTitles ? item.title : "Mission à découvrir";
  const displayed = rows.filter(item => (filter === "all" || item.done === (filter === "done"))
    && titleOf(item).toLocaleLowerCase().includes(query));
  const order = $("story-sort").value;
  if (order === "name") displayed.sort((a,b) => titleOf(a).localeCompare(titleOf(b), "fr"));
  if (order === "todo") displayed.sort((a,b) => Number(a.done !== false) - Number(b.done !== false));
  list.replaceChildren(...displayed.map(item => {
    const card = document.createElement("article");
    card.className = "story-mission";
    const number = document.createElement("small");
    number.textContent = String(rows.indexOf(item) + 1).padStart(2, "0") + (item.optional ? " · Secondaire" : "");
    const title = document.createElement("h3");
    title.textContent = titleOf(item);
    const state = document.createElement("span");
    state.textContent = item.done === true ? "Terminée" : item.done === false ? "À jouer" : "État inconnu";
    if (item.done === true) state.classList.add("story-done");
    card.append(number, title, state);
    if (item.best_ms) {
      const best = document.createElement("small");
      const seconds = Math.floor(item.best_ms / 1000);
      best.textContent = "Meilleur temps · " + Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
      card.append(best);
    }
    return card;
  }));
  if (!displayed.length) list.textContent = missions.length ? "Aucune mission dans ce filtre." : "Aucune mission lisible dans cette sauvegarde.";
}

for (const id of ["story-filter", "story-search", "story-sort", "story-secrets"]) {
  $(id).addEventListener(id === "story-search" ? "input" : "change", () => renderStory(trophiesView));
}

async function refreshAchievements() {
  if (!state) return;
  const request = ++trophiesViewRequest;
  try {
    const next = await invoke("trophies_view", { slot: trophiesSlot || null });
    if (request !== trophiesViewRequest) return;
    trophiesView = next;
  } catch (error) {
    if (request !== trophiesViewRequest) return;
    trophiesView = {
      available: false,
      message: String(error?.message ?? error),
      profile: "",
      slots: [],
      trophies: [],
      counts: { total: 0, obtained: 0, locked: 0, partial: 0, unknown: 0, percent: 0, by_grade: {} },
      stats: {},
    };
  }
  renderTrophies();
}

$("trophies-refresh").addEventListener("click", async () => {
  await refreshAchievements();
  toast("Trophées actualisés.");
});
$("trophies-search").addEventListener("input", renderTrophies);
$("trophies-grade").addEventListener("change", renderTrophies);
document.querySelectorAll(".trophies-filter").forEach((button) => button.addEventListener("click", () => {
  trophiesFilter = button.dataset.filter || "all";
  renderTrophies();
}));
$("trophies-secrets").addEventListener("change", (event) => {
  trophiesSecrets = Boolean(event.target.checked);
  renderTrophies();
});
$("trophies-slot").addEventListener("change", async (event) => {
  trophiesSlot = event.target.value;
  await refreshAchievements();
});

if (window.__TAURI__?.event?.listen) {
  window.__TAURI__.event.listen("trophies-changed", () => {
    clearTimeout(trophiesRefreshTimer);
    trophiesRefreshTimer = setTimeout(() => {
      const section = document.body.dataset.section;
      if (section === "achievements") refreshAchievements().catch(() => {});
      else if (section === "ultimate") refreshUltimate().catch(() => {});
      else if (section === "saves") refreshDataLibrary().catch(() => {});
      else if (section === "home" || section === "runtimes") refreshHomeProgress().catch(() => {});
    }, 700);
  });
  window.__TAURI__.event.listen("open-section", (event) => {
    if (event.payload) showSection(event.payload);
  });
}

/* ---------- Bibliothèques graphiques ---------- */

let graphicsRequest = 0;

function cacheCoverage(label, counts) {
  const [ready, total] = counts || [];
  if (!Number.isFinite(ready) || !Number.isFinite(total) || total <= 0 ||
      ready < 0 || ready > total) return "";
  const tick = document.createElement("div");
  const progress = document.createElement("progress");
  progress.className = "graphics-progress";
  progress.max = total;
  progress.value = ready;
  progress.setAttribute("aria-label", label);
  const caption = document.createElement("small");
  caption.textContent = label + " · " + num(ready) + " / " + num(total);
  tick.append(caption, progress);
  return tick.outerHTML;
}


async function refreshGraphicsLibraries() {
  const list = $("graphics-libraries");
  const request = ++graphicsRequest;
  list.setAttribute("aria-busy", "true");
  let libraries;
  try {
    libraries = await invoke("graphics_libraries");
  } catch (error) {
    if (request === graphicsRequest) {
      list.textContent = launcherError(error);
      list.removeAttribute("aria-busy");
    }
    return;
  }
  if (request !== graphicsRequest) return;
  list.removeAttribute("aria-busy");
  const localPaths = new Set(libraries.map(item => item.path.toLowerCase()));
  const archives = usesRuntimeManagedCache() ? [] :
    cacheCandidates.filter(item => item.compatible && !localPaths.has(item.path.toLowerCase()));
  list.replaceChildren();
  for (const library of [...libraries, ...archives]) {
    const known = library.cache_sha ? library.cache_sha.slice(0, 12) + "…" : "";
    const title = library.version?.trim() || (known ? "Cache " + known : runtimeLabelForSelection());
    const runtime = library.runtime && title.toUpperCase().startsWith(library.runtime)
      ? title : library.runtime || title;
    const present = [library.shaders && "Shaders", library.pipelines && "Pipelines"].filter(Boolean);
    const isArchive = archives.includes(library);
    const stateLabel = isArchive ? "Archive · " + mb(library.bytes) :
      [library.active && "Actif", present.join(" et "), library.updated_unix && dateOf(library.updated_unix)].filter(Boolean).join(" · ");
    const row = document.createElement("article");
    row.className = "runtime-card graphics-row";
    row.innerHTML = `
      <div class="graphics-copy">
        <h3>${escapeHtml(runtime)}</h3>
        <span>${escapeHtml(stateLabel)}</span>
        ${cacheCoverage("Shaders traduits", library.shader_counts)}
        ${cacheCoverage("Pipelines en bibliothèque", library.pipeline_counts)}
        <div class="graphics-folder" title="${escapeHtml(library.path)}">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>
          <code>${escapeHtml(library.folder ? "Dossier " + library.folder + " · " + library.path : library.path)}</code>
        </div>
        ${library.note ? `<small>${escapeHtml(library.note)}</small>` : ""}
      </div>
      <div class="graphics-actions">
        <button type="button" class="ghost small">Copier le chemin</button>
        ${library.removable ? '<button type="button" class="ghost small cache-archive">Archiver</button>' : ""}
        ${library.removable ? '<button type="button" class="ghost small cache-delete">Supprimer la bibliothèque</button>' : ""}
      </div>
    `;
    row.querySelector("button").addEventListener("click", () => copyText(library.path));
    const archive = row.querySelector(".cache-archive");
    if (archive) {
      archive.disabled = isGameActive() || preload?.state === "running";
      archive.onclick = async () => {
        if (!await confirmAction("Archiver la bibliothèque ?", "<p>Les shaders et les pipelines seront déplacés ensemble dans Data.</p>", "Archiver")) return;
        archive.disabled = true;
        try {
          await invoke("archive_graphics_library", { cacheSha: library.cache_sha, translator: library.translator });
          toast("Bibliothèque déplacée dans Data.");
        } catch (error) { toast(launcherError(error)); }
        finally { await refreshGraphicsLibraries(); }
      };
    }
    const remove = row.querySelector(".cache-delete");
    if (remove) {
      remove.disabled = isGameActive() || preload?.state === "running";
      remove.addEventListener("click", async () => {
        if (!await confirmAction("Supprimer cette bibliothèque ?", `
          <p>Les shaders et les pipelines de <b>${escapeHtml(title)}</b> seront supprimés définitivement ensemble. Le runtime devra les régénérer.</p>
          <p class="mono">${escapeHtml(library.path)}</p>`, "Supprimer la bibliothèque", true)) return;
        remove.disabled = true;
        try {
          await invoke("delete_graphics_library", { cacheSha: library.cache_sha, translator: library.translator });
          await refreshAll();
          toast("Bibliothèque supprimée.");
        } catch (error) {
          toast(launcherError(error));
        } finally {
          await refreshGraphicsLibraries();
        }
      });
    }
    list.append(row);
  }
  if (!list.childElementCount) list.textContent = "Aucune bibliothèque graphique détectée.";
}

$("graphics-libraries-refresh").addEventListener("click", refreshGraphicsLibraries);

/* ---------- Moniteurs ---------- */

function renderMonitors() {
  if (!state) return;
  const select = $("monitor-select");
  if (!select) return;
  const automatic = document.documentElement.lang === 'en' ? 'Automatic' : 'Automatique';
  const options = monitors.map((monitor, index) => new Option(
    `${document.documentElement.lang === 'en' ? 'Display' : 'Écran'} ${index + 1} — ${monitor.name || monitor.id} (${monitor.width}×${monitor.height} @ ${Math.round(monitor.refresh)} Hz)`,
    monitor.id
  ));
  if (state.native_monitor_sync) options.unshift(new Option(automatic, ""));
  const saved = state.settings.monitor;
  const missing = saved && !monitors.some(m => m.id === saved);
  if (missing) options.push(new Option(saved + " · " + (document.documentElement.lang === "en" ? "Disconnected" : "Déconnecté"), saved));
  select.replaceChildren(...options);
  const target = monitors.find(monitor => monitor.id === saved) || monitors.find(monitor => monitor.primary) || monitors[0];
  select.value = missing ? saved : state.native_monitor_sync && !saved ? "" : (target?.id ?? "");
  $("monitor-detail").textContent = target
    ? `${target.name || target.id} · ${target.width}×${target.height} · ${Math.round(target.refresh)} Hz${target.primary ? ` · ${document.documentElement.lang === 'en' ? 'primary display' : 'écran principal'}` : ''}${saved && !monitors.some(m => m.id === saved) ? ` · ${document.documentElement.lang === 'en' ? 'saved display missing, fallback to primary' : 'écran enregistré absent, repli sur le principal'}` : ''}`
    : t('ach.unavailable');
  $("monitor-list").innerHTML = monitors.map((monitor, index) => `<div class="monitor-item${target && monitor.id === target.id ? " active" : ""}">
    <b>${document.documentElement.lang === 'en' ? 'Display' : 'Écran'} ${index + 1}${monitor.primary ? `<span class="tag">${document.documentElement.lang === 'en' ? 'PRIMARY' : 'PRINCIPAL'}</span>` : ""}</b>
    <small>${escapeHtml(monitor.name || monitor.id)} · ${monitor.width}×${monitor.height} · ${Math.round(monitor.refresh)} Hz · ${Math.round(monitor.dpi || 96)} DPI</small>
  </div>`).join("") || `<p class="modal-note">${escapeHtml(t('ach.unavailable'))}</p>`;
}

async function refreshMonitors(render = true) {
  try { monitors = await invoke("list_monitors"); } catch { monitors = []; }
  if (render) renderMonitors();
}

$("monitor-refresh").addEventListener("click", async () => {
  const [fresh] = await Promise.all([invoke("load_state").catch(() => null), refreshMonitors(false)]);
  if (state && fresh) state.settings.monitor = fresh.settings.monitor;
  renderMonitors();
  toast(t("settings.monitorsDetected"));
});
$("monitor-select").addEventListener("change", async event => {
  try {
    state = await invoke("set_preference", { field: "monitor", value: event.target.value });
    renderMonitors();
    toast(t("settings.monitorSaved"));
  } catch (error) { toast(String(error?.message ?? error)); }
});

/* ---------- Langue / arrière-plan ---------- */

async function applyLanguage(language) {
  const lang = language === "en" ? "en" : "fr";
  window.mzzApplyLanguage?.(lang);
  renderHomeProgress();
  $("language-select").value = lang;
  const section = document.body.dataset.section || "home";
  $("crumb").textContent = t(section === "home" ? "home.crumb" : SECTIONS[section].crumb);
  updateHome();
  renderRuntimePage();
  renderMonitors();
  renderTrophies();
  renderPreloadStatus();
  renderSessionStats();
  setCollapsed(isCollapsed());
  syncWindowState();
}

$("language-select").addEventListener("change", async event => {
  const lang = event.target.value === "en" ? "en" : "fr";
  try {
    state = await invoke("set_preference", { field: "language", value: lang });
    await applyLanguage(lang);
    toast(lang === "en" ? "Interface language saved." : "Langue de l’interface enregistrée.");
  } catch (error) { toast(String(error?.message ?? error)); }
});
$("bg-animation").disabled = true;
$("bg-interval").disabled = true;
if ($("bg-count")) $("bg-count").textContent = "1 / 1";

/* ---------- Précompilation ---------- */

const PRELOAD_STEPS = ["starting", "shaders", "pipelines", "library", "final"];

function preloadPhaseIndex(phase) {
  const index = PRELOAD_STEPS.indexOf(phase);
  return index < 0 ? 0 : index;
}

function formatDuration(seconds) {
  const s = Math.max(0, Math.round(Number(seconds) || 0));
  const min = Math.floor(s / 60);
  return min ? `${min} min ${String(s % 60).padStart(2, "0")} s` : `${s} s`;
}

function preparationView(status) {
  const running = status?.state === "running";
  const verified = !!status?.verified;
  const failed = status?.state === "failed";
  const unavailable = status?.state === "unavailable";
  const cacheLabel = unavailable
    ? t("preload.unavailable")
    : t(status?.cache_compatible
        ? (status?.scope === "used" ? "preload.cacheSubset" : "preload.cacheCompatible")
        : status?.cache_present ? "preload.cacheUnverified" : status ? "card.shadersEmpty" : "preload.idle");
  const label = verified ? t("preload.done") : running
    ? t(`preload.${status.phase || "starting"}`, {}, t("preload.running"))
    : t({ failed: "preload.failed", cancelled: "preload.cancelled", done: "preload.partial", launched: "preload.game", unavailable: "preload.unavailable" }[status?.state] || "preload.idle");
  const count = value => value == null ? "—" : num(value);
  // Audited denominator of the game build. The runtime receipt counts the
  // game and its host dependencies together; the interface must not present
  // the dependency refusals as game refusals.
  const GAME_CONTAINERS = 25985;
  const known = Number(status?.shaders_known ?? 0);
  const deps = Math.max(0, known - GAME_CONTAINERS);
  const refused = Number(status?.shaders_refused ?? 0);
  const depsRefused = Math.min(refused, deps);
  const gameRefused = Math.max(0, refused - depsRefused);
  let counts = t("preload.counts", {
    shaders: count(status?.shaders_translated), shaderTotal: count(status?.shaders_known),
    gameKnown: count(GAME_CONTAINERS), gameRefused: count(gameRefused), deps: count(deps),
    recipes: count(status?.pipelines_known), selected: count(status?.pipelines_selected),
    attempted: count(status?.driver_attempted), driverRefused: count(status?.driver_refused),
    shaderRefused: count(status?.shaders_refused),
    pipelines: count(status?.library_ready), pipelineTotal: count(status?.library_total)
  });
  if (status?.coverage_percent != null) {
    const decimal = (navigator.language || "fr").startsWith("fr") ? "," : ".";
    const percent = Number(status.coverage_percent).toFixed(2).replace(".", decimal);
    counts += ` · ${t("preload.coverage", { percent })}`;
  }
  if (status?.shader_files_skipped) counts += ` · ${num(status.shader_files_skipped)} fichiers shader déjà préparés`;
  const warm = status?.recipes_to_warm == null ? "—" : t("preload.warmDetails", {
    considered: count(status.recipes_to_warm), aliases: count(status.pipeline_aliases),
    reused: count(status.pipelines_reused), withoutHost: count(status.recipes_without_host),
  });
  const eta = running && status?.eta_s != null ? t("preload.etaPhase", { time: formatDuration(status.eta_s) }) : "—";
  return { running, verified, failed, unavailable, cacheLabel, label, counts, warm, percent: status?.percent ?? null, eta };
}

function paintPreparationProgress(prefix, { percent, running }) {
  $(`${prefix}-percent`).textContent = percent != null ? `${num(Math.floor(percent))} %` : "—";
  const bar = $(`${prefix}-progress`);
  bar.style.width = `${percent ?? 0}%`;
  bar.classList.toggle("indeterminate", percent == null && running);
}

function renderPreloadStatus(status = preload) {
  const view = preparationView(status);
  const { running, verified, failed, unavailable } = view;
  const phaseIndex = preloadPhaseIndex(status?.phase);
  $("preload-drawer").classList.toggle("verified", verified);
  $("preload-phase").textContent = view.label;
  const enriched = status?.enriched ? ` · ${t("preload.enriched")}` : "";
  const noRecipes = status?.state === "done" && status?.pipelines_known === 0;
  $("preload-detail").textContent = noRecipes
    ? `${runtimeLabelForSelection()} · ${t("preload.noRecipes")}`
    : `${runtimeLabelForSelection()} · ${view.cacheLabel}${enriched}`;
  paintPreparationProgress("preload", view);
  $("preload-counts").textContent = view.counts;
  $("preload-warm-details").textContent = view.warm;
  $("preload-elapsed").textContent = status?.id ? formatDuration(status.elapsed_s) : "—";
  $("preload-eta").textContent = view.eta;
  const errors = [];
  if ((failed || unavailable) && status.message) errors.push(status.message);
  if (status?.shaders_refused > 0 || status?.driver_refused > 0 || status?.errors > 0) {
    errors.push(t("preload.refused", { shaders: status.shaders_refused ?? "—", pipelines: status.driver_refused ?? "—", errors: status.errors }));
  }
  $("preload-errors").hidden = !errors.length;
  $("preload-errors").textContent = errors.join("\n");
  const inventory = shaderInventory;
  const inv = $("preload-inventory");
  if (inv) inv.textContent = inventory?.result
    ? t("preload.inventory", {
        date: String(inventory.generated_at || "").slice(0, 10),
        translated: inventory.result.unique_emitted == null ? "—" : num(inventory.result.unique_emitted),
        refused: inventory.result.unique_refused == null ? "—" : num(inventory.result.unique_refused),
      }) + (inventory.stale ? ` · ${t("preload.inventoryStale")}` : "")
    : "—";
  $("preload-log").textContent = (status?.tail || []).join("\n");
  $("preload-steps").innerHTML = PRELOAD_STEPS.map((step, index) => {
    const done = verified || index < phaseIndex;
    const currentStep = index === phaseIndex && running;
    const partial = step === "final" && !verified && status?.state === "done";
    return `<span class="preload-step${done ? " done" : ""}${currentStep ? " current" : ""}${partial ? " partial" : ""}">${escapeHtml(t(partial ? "preload.partialStage" : `preload.${step}`))}</span>`;
  }).join("");
  $("preload-cancel").hidden = !running;
  $("home-prep-cancel").hidden = !running;
  $("preload-start").disabled = running || !state?.runtime?.valid || !state?.game?.valid || isGameActive();
  $("preload-rebuild").disabled = $("preload-start").disabled || !state?.portable_install;
}

function runtimeLabelForSelection() {
  const path = state?.settings?.runtime_path;
  const entry = runtimeEntries.find(item => item.path === path);
  return entry ? runtimeLabel(entry) : path || "—";
}

function openPreload() {
  if (usesRuntimeManagedCache()) {
    toast(t("runtime.cacheManaged"));
    return;
  }
  $("preload-drawer").hidden = false;
  renderPreloadStatus(preload);
  refreshPreparation().catch(error => toast(String(error?.message ?? error)));
}

function closeDrawers() {
  for (const id of ["stats-drawer", "logs-drawer", "preload-drawer"]) {
    const el = $(id);
    if (el) el.hidden = true;
  }
}

document.querySelectorAll("[data-close]").forEach(button => button.addEventListener("click", () => { $(button.dataset.close).hidden = true; }));

function schedulePreloadPoll() {
  clearTimeout(preloadPollTimer);
  preloadPollTimer = setTimeout(pollPreload, 900);
}

async function pollPreload() {
  try {
    await refreshPreparation();
  } catch (error) {
    $("preload-detail").textContent = String(error?.message ?? error);
    if (preload?.state === "running") schedulePreloadPoll();
  }
}

let preparationRequest = 0;
let shaderInventory = null;
async function refreshPreparation(refreshDetails = true) {
  const request = ++preparationRequest;
  const [status, inventory] = await Promise.all([
    invoke("graphics_preparation"),
    refreshDetails ? invoke("shader_inventory").catch(() => null) : Promise.resolve(null),
  ]);
  if (request !== preparationRequest) return;
  preload = status;
  if (refreshDetails) shaderInventory = inventory;
  renderPreloadStatus();
  if (status.state === "running") {
    schedulePreloadPoll();
  } else if (refreshDetails) {
    // The preparation belongs to the backend. When it ends, the frontend must
    // reload the real cache and the canonical launcher state: the old code
    // only refreshed when a poll had seen `running`, so a 4-second preparation
    // could finish before the first poll and leave the home page on PRÉPARER.
    await refreshCache();
    if (state) {
      try { state.launcher = await invoke("launcher_status"); } catch {}
      renderRuntimePage();
    }
  }
  updateHome();
}

async function startPreload(mode = "only") {
  if (!state?.runtime?.valid) { toast(t('preload.noRuntime')); return; }
  if (gameRunning) { toast(t('preload.gameRunning')); return; }
  const ok = await confirmAction(
    mode === "rebuild" ? t('preload.rebuildTitle') : t('preload.confirmTitle'),
    `<p>${escapeHtml(mode === "rebuild" ? t('preload.rebuildCopy') : t('preload.confirmCopy'))}</p><p class="modal-note">${escapeHtml(state.settings.runtime_path)}</p>`,
    mode === "rebuild" ? t('preload.rebuild') : t('preload.start')
  );
  if (!ok) return;
  try {
    // Preparation always targets the persisted runtime displayed on the home page.
    ++preparationRequest;
    preload = await invoke("preload_start", { settings: state.settings, mode });
    renderPreloadStatus();
    updateHome();
    schedulePreloadPoll();
  } catch (error) { toast(String(error?.message ?? error)); }
}

$("home-preload").addEventListener("click", openPreload);
$("preload").addEventListener("click", openPreload);
$("preload-start").addEventListener("click", () => startPreload("full"));
$("preload-rebuild").addEventListener("click", () => startPreload("rebuild"));
async function cancelPreparation() {
  try {
    await invoke("preload_cancel");
    await refreshPreparation();
  } catch (error) { toast(String(error?.message ?? error)); }
}
$("preload-cancel").addEventListener("click", cancelPreparation);
$("home-prep-cancel").addEventListener("click", cancelPreparation);

/* ---------- Statistiques ---------- */

function renderSessionStats() {
  const body = $("stats-body");
  if (!body) return;
  if (!session) {
    body.innerHTML = `<div class="empty-panel" style="padding:30px 10px"><p>${escapeHtml(t('stats.noSession'))}</p></div>`;
    return;
  }
  const fps = session.fps_median != null ? Number(session.fps_median).toFixed(1) : null;
  const freezes = session.over_50 != null ? `${num(session.over_50)} > 50 ms · ${num(session.over_100)} > 100 ms` : t('stats.unavailable');
  const duration = value => value == null ? t("stats.unavailable") : `${Number(value).toFixed(1)} ms`;
  body.innerHTML = `
    <div class="stat-block">
      <h3>${escapeHtml(t(`stats.kind.${session.kind}`))}</h3>
      <div class="stat-big"><strong>${fps ?? '—'}</strong><small>${escapeHtml(t('stats.fps'))}</small></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.average'))}</span><b>${escapeHtml(t('stats.unavailable'))}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.low1'))}</span><b>${escapeHtml(t('stats.unavailable'))}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.frametime'))}</span><b>${duration(session.median_ms)}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.frametime95'))}</span><b>${duration(session.p95_ms)}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.frametime99'))}</span><b>${duration(session.p99_ms)}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.freezes'))}</span><b>${freezes}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.frames'))}</span><b>${session.frames != null ? num(session.frames) : t('stats.unavailable')}</b></div>
    </div>
    <div class="stat-block">
      <h3>${escapeHtml(t('stats.ram'))} / ${escapeHtml(t('stats.vram'))}</h3>
      <div class="stat-row"><span>${escapeHtml(t('stats.ram'))}</span><b>${session.committed_mb != null ? `${num(session.committed_mb)} Mo` : t('stats.unavailable')}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.vram'))}</span><b>${session.card_used_mb != null ? `${num(session.card_used_mb)} / ${num(session.card_budget_mb)} Mo` : t('stats.unavailable')}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.shared'))}</span><b>${session.shared_mb != null ? `${num(session.shared_mb)} Mo` : t('stats.unavailable')}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.present'))}</span><b>${session.present_attempts != null ? `${num(session.present_attempts)}${session.present_refused ? ` · ${num(session.present_refused)} refusés` : ''}` : t('stats.unavailable')}</b></div>
    </div>
    <div class="stat-block">
      <h3>${escapeHtml(t('stats.runtime'))}</h3>
      <div class="stat-row"><span>${escapeHtml(t('stats.profile'))}</span><b>${escapeHtml(session.profile || '—')}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.runtime'))}</span><b>${escapeHtml(session.runtime_name || '—')}</b></div>
      <div class="stat-row"><span>${escapeHtml(t('stats.log'))}</span><b title="${escapeHtml(session.log || '')}">${escapeHtml((session.log || '').split(/[\\\\/]/).pop() || '—')}</b></div>
    </div>`;
}

$("home-stats").addEventListener("click", async () => {
  $("stats-drawer").hidden = false;
  try {
    const entries = await invoke("list_logs");
    const select = $("stats-select");
    select.replaceChildren(...entries.map(entry => new Option(`${entry.name} · ${dateOf(entry.modified)}`, entry.path)));
    if (session?.log && entries.some(entry => entry.path === session.log)) select.value = session.log;
    await refreshSession(select.value || null);
    renderSessionStats();
  } catch (error) { toast(launcherError(error)); }
});
$("stats-select").addEventListener("change", async event => {
  await refreshSession(event.target.value);
  renderSessionStats();
});

/* ---------- Journaux ---------- */

async function openLogsDrawer() {
  $("logs-drawer").hidden = false;
  $("logs-body").textContent = t('logs.loading');
  currentLog = "";
  try {
    logs = await invoke("list_logs");
    if (!logs.length) {
      $("logs-select").replaceChildren();
      $("logs-body").textContent = t('logs.none');
      return;
    }
    $("logs-select").replaceChildren(...logs.map(log => new Option(`${log.name} · ${dateOf(log.modified)}`, log.path)));
    $("logs-select").value = logs[0].path;
    await loadLog(logs[0].path);
  } catch (error) { $("logs-body").textContent = String(error?.message ?? error); }
}

async function loadLog(path) {
  if (!path) return;
  currentLog = "";
  $("logs-body").textContent = t('logs.loading');
  try {
    const text = await invoke("read_log", { path, tail: 500 });
    if ($("logs-select").value !== path) return;
    currentLog = text;
    $("logs-body").textContent = currentLog || t('logs.missing');
    $("logs-body").scrollTop = $("logs-body").scrollHeight;
  } catch (error) { $("logs-body").textContent = String(error?.message ?? error); }
}

$("home-logs").addEventListener("click", openLogsDrawer);
$("logs-select").addEventListener("change", event => loadLog(event.target.value));
$("logs-open-folder").addEventListener("click", () => invoke("open_logs").catch(error => toast(String(error?.message ?? error))));
$("logs-copy").addEventListener("click", () => { if (currentLog) copyText(currentLog); });

$("home-open-game").addEventListener("click", () => invoke("open_game_folder", { settings: collectSettings() }).catch(error => toast(String(error?.message ?? error))));

/* ---------- Vérification ---------- */

let verifyBusy = false;
const verifyChecks = {};

function verifyLabel(id) {
  const labels = { game: "Jeu", runtime: "Runtime", cache: "Cache", dry: "DryRun précompilation" };
  return labels[id] || id;
}

function renderVerifyPanel() {
  const panel = $("verify-panel");
  if (!panel) return;
  const order = ["game", "runtime", "cache", "dry"];
  const done = order.filter((id) => verifyChecks[id] === "ok" || verifyChecks[id] === "fail").length;
  $("verify-detail").textContent = `${done}/${order.length} étape(s) vérifiée(s)`;
  const bar = $("verify-progress");
  bar.hidden = false;
  bar.value = (done / order.length) * 100;
  $("verify-steps").innerHTML = order.map((id) => {
    const st = verifyChecks[id] || "pending";
    const icon = st === "ok" ? "✓" : st === "fail" ? "✕" : st === "running" ? "…" : "○";
    const color = st === "ok" ? "var(--ok)" : st === "fail" ? "var(--bad)" : "";
    const text = verifyChecks[id + "_text"] || (st === "running" ? "Vérification en cours…" : "En attente");
    return `<div style="margin:4px 0;color:${color}"><b>${icon} ${verifyLabel(id)}</b> — <span style="color:var(--muted)">${escapeHtml(text)}</span></div>`;
  }).join("");
}

async function runVerificationAll() {
  if (verifyBusy) return;
  verifyBusy = true;
  const panel = $("verify-panel");
  panel.hidden = false;
  for (const id of ["game", "runtime", "cache", "dry"]) {
    delete verifyChecks[id];
    delete verifyChecks[id + "_text"];
  }
  renderVerifyPanel();
  const step = async (id, fn) => {
    verifyChecks[id] = "running";
    renderVerifyPanel();
    try {
      const result = await fn();
      verifyChecks[id] = result.ok ? "ok" : "fail";
      verifyChecks[id + "_text"] = result.text;
    } catch (error) {
      verifyChecks[id] = "fail";
      verifyChecks[id + "_text"] = error.message;
    }
    renderVerifyPanel();
  };
  try {
    await step("game", async () => {
      const d = await invoke("detect_game_cmd", { path: $("game-dir").value.trim() });
      state.game = d;
      updateHome();
      return { ok: d.valid, text: `${d.message} · ${d.exe} · ${(d.size / 1048576).toFixed(1)} Mo · SHA ${d.sha256.slice(0, 16)}…` };
    });
    await step("runtime", async () => {
      const { runtime: d } = await invoke("load_state");
      state.runtime = d;
      updateHome();
      return { ok: d.valid, text: `${d.message} · ${d.exe} · ${(d.size / 1048576).toFixed(1)} Mo · SHA ${d.sha256.slice(0, 16)}…` };
    });
    await step("cache", async () => {
      const c = await invoke("cache_status");
      return { ok: c.exists && c.files > 0, text: `${c.files} fichiers · ${(c.bytes / 1048576).toFixed(1)} Mo · ${c.path}` };
    });
    await step("dry", async () => {
      const p = await invoke("preload_dry_run", { settings: collectSettings(), mode: "only" });
      const data = (p.env || []).find((e) => e[0] === "VICTORY_DATA_DIR");
      return { ok: true, text: `${p.command} · profil ${p.profile} · data ${data ? data[1] : "?"} · jeu ${p.game_running ? "en cours" : "fermé"}` };
    });
  } finally { verifyBusy = false; }
}

function setupVerifyUi() {
  const btn = $("verify-runtime");
  if (!btn || $("verify-panel")) return;
  const row = btn.closest(".setting-row");
  const panel = document.createElement("div");
  panel.className = "setting-row";
  panel.id = "verify-panel";
  panel.hidden = true;
  panel.innerHTML = `<div class="setting-copy"><b>Vérification de l'installation</b><small id="verify-detail"></small><progress id="verify-progress" style="width:100%;height:6px" hidden></progress><div id="verify-steps" style="font-size:12px;margin-top:6px"></div></div><div class="setting-control"><button class="ghost" id="verify-close">Fermer</button></div>`;
  row.after(panel);
  $("verify-close").addEventListener("click", () => { panel.hidden = true; });
}
setupVerifyUi();

let mainWindowReady = false;

async function splashStep(text) {
  if (mainWindowReady) return;
  try { await window.__TAURI__.core.invoke("splash_step", { step: text }); } catch {}
}

window.splashStep = splashStep;

async function bootMark(event) {
  try {
    await window.__TAURI__.core.invoke("client_log", {
      level: "info", component: "startup", event, context: {}
    });
  } catch {}
}
window.bootMark = bootMark;

async function revealMainWindow() {
  if (mainWindowReady) return;
  mainWindowReady = true;
  try {
    await invoke("splash_close");
  } catch {
    try { await appWindow?.show(); await appWindow?.setFocus(); } catch {}
  }
}

async function offerStartupUpdate(update) {
  if (!update?.available || !update.launcher_url || !update.launcher_signature ||
      !/^[a-f0-9]{64}$/i.test(update.launcher_sha256 || "")) return;
  let finish;
  const decision = new Promise(resolve => { finish = resolve; });
  let installing = false;
  const display = (phase, message = "", percent = null) =>
    invoke("splash_update_view", { phase, version: update.latest, message, percent });
  const unlisten = await window.__TAURI__.event.listen("startup-update-choice", async ({ payload }) => {
    if (installing) return;
    if (payload === "later") { finish(); return; }
    if (payload !== "install") return;
    installing = true;
    try {
      await display("installing", "Téléchargement…");
      await downloadLauncherUpdate(update, ({ percent, message }) => display("installing", message, percent));
    } catch (error) {
      installing = false;
      try { await display("error", launcherError(error)); }
      catch { finish(); }
    }
  });
  try {
    if (await display("offer")) await decision;
  } finally { unlisten(); }
}

/* ---------- Démarrage ---------- */

(async function boot() {
  bindWindowControls();
  try {
    await window.__TAURI__.event.listen("mzz-close-requested", () => askClose("close"));
    await window.__TAURI__.event.listen("mzz-quit-requested", () => askClose("quit"));
    await window.__TAURI__.event.listen("shortcut-launch-error", event => toast(String(event.payload)));
    await restoreWindowSize();
    await bootMark("restore_window_done");
    await refreshAll();
    await bootMark("refresh_all_done");
    const initialSection = state.pending_page || "home";
    document.body.dataset.section = initialSection;
    showSection(initialSection, { initial: true });
    setCollapsed(localStorage.getItem("mzz-sidebar-collapsed") === "true");
    syncSidebar();
    await splashStep("Recherche de mises à jour…");
    const startupResult = await Promise.race([startupUpdate, new Promise(resolve => setTimeout(resolve, 6500))]);
    try { await offerStartupUpdate(startupResult); } catch { /* Continue boot if the splash is unavailable. */ }
    await revealMainWindow();
    refreshRuntimeUi();
    pollGameStatus();
    pollTrayRequests();
    setInterval(pollTrayRequests, 1000);
    setInterval(pollGameStatus, 2000);
    setInterval(refreshRuntimeUi, 2000);
    window.addEventListener("focus", () => refreshRuntimeUi());
    if (!state.settings.onboarding_done) {
      openWizard();
    } else if (state.game.valid && !state.runtime.valid) {
      // 1.0.4 could finish onboarding with an empty runtime path. A missing
      // runtime is a normal configuration step, not an error: reopen the
      // wizard directly on the runtime step.
      openWizard().then(() => setWizardStep(2));
    }
  } catch (error) {
    $("play-reason").hidden = false;
    $("play-reason").textContent = String(error?.message ?? error);
    toast(t('error.api'));
    await revealMainWindow();
  }
})();


/* ---------- PortWatch Lab ---------- */

let communityCatalog;

async function refreshCommunityCatalog({ force = false } = {}) {
  const list = $("community-list");
  if (force || !communityCatalog) {
    const button = $("community-refresh");
    button.disabled = true;
    try { communityCatalog = await invoke("community_catalog", { force }); }
    catch {
      if (!communityCatalog) { list.textContent = "Catalogue indisponible."; return; }
    } finally { button.disabled = false; }
  }
  const format = (value) => Number(value).toLocaleString(document.documentElement.lang, { maximumFractionDigits: 1 });
  const selectedMode = $("community-mode").value;
  const detected = communityCatalog.hardware?.adapters || [];
  const requested = $("community-gpu").value;
  const local = $("community-sort").value === "mine";
  const automatic = [...new Set(detected.map(adapter => adapter.vendor))];
  const gpu = requested || (local && automatic.length === 1 ? automatic[0] : "");
  const hasCohort = local && Boolean(gpu);
  const vendorFps = data => data.byVendor?.[gpu]?.fps ?? -1;
  const compare = (a, b) => (hasCohort ? vendorFps(b) - vendorFps(a) : 0)
    || b.score - a.score || b.reports - a.reports;
  const entries = communityCatalog.records || [];
  const ranked = entries.flatMap(entry => {
    const choices = Object.entries(entry.modes).filter(([mode, data]) =>
      (selectedMode === "best" || mode === selectedMode) && (!gpu || data.byVendor?.[gpu]?.reports > 0));
    const best = choices.sort((a, b) => compare(a[1], b[1]))[0];
    return best ? [{ entry, mode: best[0], data: best[1] }] : [];
  }).sort((a, b) => compare(a.data, b.data));
  const watch = !gpu && selectedMode === "best" ? entries.filter(entry => !Object.keys(entry.modes).length) : [];
  const date = Date.parse(communityCatalog.updated);
  const stamp = Number.isFinite(date) ? "Publié par PortWatch Lab le " + new Date(date).toLocaleString(locale()) : "Mesures de PortWatch Lab";
  const adapters = detected.map(adapter => adapter.name).join(" / ");
  const cohort = local ? (hasCohort ? " · Tri par IPS du groupe " + gpu + " (tous modèles confondus)"
    : " · Choisis un GPU pour afficher les résultats du groupe correspondant.") : "";
  $("community-meta").textContent = stamp + (communityCatalog.offline ? " · Dernier relevé disponible hors ligne" : "")
    + (adapters ? " · GPU détecté : " + adapters : "")
    + (communityCatalog.hardware?.cpu ? " · " + communityCatalog.hardware.cpu : "") + cohort;
  const card = (entry, mode, data, rank) => {
    const fps = gpu ? data?.byVendor?.[gpu]?.fps : data?.fps;
    const reportModes = data ? Object.keys(entry.modes) : entry.reported || [];
    const chips = ["off", "on"].filter(key => reportModes.includes(key)).map(key =>
      `<span class="community-chip${key === mode ? " selected" : ""}">RT ${key.toUpperCase()}${data ? "" : " signalé"}</span>`).join("");
    const platforms = Object.keys(data?.byOs || {});
    const vendors = Object.keys(data?.byVendor || {});
    const host = entry.url.startsWith("https://github.com/") ? "GitHub" : "Dépôt";
    return `<article class="runtime-card community-row">
      <strong class="community-rank" aria-label="${rank ? "Rang " + rank : "À suivre"}">${rank || "—"}</strong>
      ${entry.avatar ? `<img class="project-avatar" src="assets/community/${escapeHtml(entry.avatar)}" alt="">` : ""}
      <div class="community-project"><h3>${escapeHtml(entry.name)}</h3>
        <span>${escapeHtml([...platforms, ...vendors].join(" · ") || "Build en suivi")}</span>
        ${chips ? `<div class="community-chips">${chips}</div>` : ""}</div>
      <div class="community-score">${data ? `<b>${format(data.score)} / 100</b>
        <progress value="${boundedPercent(data.score)}" max="100" aria-label="Score PortWatch"></progress>
        <span>${fps == null ? "" : `${format(fps)} IPS${gpu ? " " + escapeHtml(gpu) : ""} · `}${format(gpu ? data.byVendor?.[gpu]?.reports : data.reports)} rapports</span>`
        : `<span>${format(entry.testers)} testeurs · données à consolider</span>`}</div>
      <button class="ghost small community-source" data-project="${escapeHtml(entry.id)}" type="button">${host} ↗</button>
    </article>`;
  };
  list.innerHTML = ranked.map(({ entry, mode, data }, i) => card(entry, mode, data, i + 1)).join("")
    + (watch.length ? `<h3 class="community-watch">Builds à suivre</h3>${watch.map(entry => card(entry)).join("")}` : "");
  if (!list.childElementCount) list.textContent = "Aucun résultat publié pour ces filtres.";
}

$("community-mode").addEventListener("change", () => refreshCommunityCatalog());
$("community-sort").addEventListener("change", () => refreshCommunityCatalog());
$("community-refresh").addEventListener("click", () => refreshCommunityCatalog({ force: true }));
$("community-gpu").addEventListener("change", () => refreshCommunityCatalog());
