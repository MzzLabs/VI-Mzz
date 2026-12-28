const $ = (id) => document.getElementById(id);

const t = (key, vars = {}, fallback = '') => (window.mzzT ? window.mzzT(key, vars, fallback) : fallback || key);
const invoke = (cmd, args) => {
  const api = window.__TAURI__;
  if (!api || !api.core || typeof api.core.invoke !== "function") {
    throw new Error(t('error.api', {}, "API Tauri indisponible : lance l'application compilée."));
  }
  return api.core.invoke(cmd, args);
};
const appWindow = (() => {
  try { return window.__TAURI__.window.getCurrentWindow(); } catch { return null; }
})();

const AB_SHA = "72bcba914b0ca0856158146c11d280441298ccbe336ef388d57b2a6098619cf1";
const CANDIDATE_SHA = "4b18447b5ca9f867c94d2e136d146d581b42b64a7072201eee2d25591f7dbe35";

const ICON_MAXIMIZE = '<svg viewBox="0 0 16 16"><rect x="3.5" y="3.5" width="9" height="9" rx="1"/></svg>';
const ICON_RESTORE = '<svg viewBox="0 0 16 16"><path d="M5.5 5.5V4a1 1 0 0 1 1-1H12a1 1 0 0 1 1 1v5.5a1 1 0 0 1-1 1h-1.5"/><rect x="3" y="5.5" width="7.5" height="7.5" rx="1"/></svg>';

const textFields = ["game_dir", "runtime_path"];
const selectFields = ["console", "s_res", "dlss", "dlss_model", "framegen", "fps_cap", "ambient", "ambient_air", "relay", "card_steps", "join_parts", "submit_frames", "held_levels", "language", "bg_interval"];
const checkFields = ["ray_tracing", "fullscreen", "ambient_specular", "water_light", "thin", "texture_no_wait", "bg_animation"];
const idFor = (key) => key === "language" ? "language-select" : key.replaceAll("_", "-");

// These executable names share the backend launch contract for runtimes
// that own their cache. The inventory provides the display identity.
function usesRuntimeManagedCache() {
  return /(^|[\\/])(Grand Theft Auto VI|larp|vodka|vodka-continued|MiniXS|MiniVI)\.exe$/i.test(state?.settings?.runtime_path ?? "");
}

let state = null;
let cache = null;
let cacheCandidates = [];
let saves = null;
let preload = null;
let session = null;
let progress = null;
let containers = [];
let runtimeEntries = [];
let detectedNvidiaRtx = false;
let runtimeUiPending = false;
let runtimeFileStamp;
let monitors = [];
let runtimeFailure = "";
let dirty = false;
let profileSettings = {};
let busy = false;
let verifying = false;
let closing = false;
let rendererPid = null;
let gameRunning = false;
let launchGraceUntil = 0;
let toastTimer = null;
let autoCollapsed = false;
let modalResolve = null;
let modalLastFocus = null;
let preloadPollTimer = null;
let logs = [];
let currentLog = "";

/* ---------- Formatteurs ---------- */

const locale = () => (document.documentElement.lang === 'en' ? 'en-US' : 'fr-FR');
const num = (value) => Number(value || 0).toLocaleString(locale());
const mb = (bytes) => `${((Number(bytes) || 0) / 1048576).toFixed(bytes >= 10485760 ? 0 : 1)} Mo`;
const dateOf = (seconds) => (seconds ? new Date(seconds * 1000).toLocaleString(locale()) : '—');

/* ---------- Toasts ---------- */

function toast(message) {
  const el = $("toast");
  const text = String(message ?? "").trim();
  if (!text) { el.hidden = true; return; }
  el.textContent = text;
  el.hidden = false;
  requestAnimationFrame(() => el.classList.add("show"));
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    el.classList.remove("show");
    setTimeout(() => { el.hidden = true; }, 180);
  }, 2800);
}

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

/* ---------- Fenêtre sans barre native ---------- */

async function syncWindowState() {
  if (!appWindow) return;
  try {
    const maximized = await appWindow.isMaximized();
    $("win-max").innerHTML = maximized ? ICON_RESTORE : ICON_MAXIMIZE;
    $("win-max").title = maximized ? (document.documentElement.lang === 'en' ? "Restore" : "Restaurer") : (document.documentElement.lang === 'en' ? "Maximize" : "Agrandir");
    $("win-max").setAttribute("aria-label", $("win-max").title);
    document.body.classList.toggle("maximized", maximized);
  } catch { /* état indisponible : on garde l'icône courante */ }
}

function bindWindowControls() {
  if (!appWindow) {
    for (const id of ["win-max", "win-close"]) {
      $(id).addEventListener("click", () => toast(t('error.api')));
    }
    return;
  }
  $("win-max").addEventListener("click", async () => {
    try { await appWindow.toggleMaximize(); await syncWindowState(); } catch (error) { toast(error.message); }
  });
  $("win-close").addEventListener("click", () => askClose("close"));
  $("win-min").addEventListener("click", () => appWindow.minimize().catch(error => toast(launcherError(error))));
  // WebView2 does not always honour the declarative drag attribute; start the
  // native move explicitly from the top bar and the brand rail. Interactive
  // children keep their own clicks.
  for (const handle of [document.querySelector(".topbar"), document.querySelector(".brand")]) {
    if (!handle) continue;
    handle.addEventListener("mousedown", async (event) => {
      if (event.button !== 0) return;
      if (event.target.closest("button, select, input, textarea, a, .window-controls")) return;
      event.preventDefault();
      try {
        if (event.detail === 2) {
          await appWindow.toggleMaximize();
          await syncWindowState();
        } else {
          await appWindow.startDragging();
        }
      } catch (error) {
        console.warn("Déplacement de la fenêtre", error);
      }
    });
  }
  if (typeof appWindow.onResized === "function") appWindow.onResized(() => { syncWindowState(); });
  document.querySelectorAll(".resize-grip").forEach((grip) => {
    grip.addEventListener("mousedown", async (event) => {
      event.preventDefault();
      try { await appWindow.startResizeDragging(grip.dataset.resize); }
      catch (error) { toast(error.message); }
    });
  });
  window.addEventListener("resize", syncWindowState);
  syncWindowState();
}

/* ---------- Fermeture ---------- */

let closeDialogOpen = false;
const editedSettings = new Set();

function launcherError(error) {
  const message = String(error?.message ?? error);
  const key = {
    preload_active: "close.preloadActive",
    game_active: "close.gameActive",
    save_operation_active: "saves.operationActive",
    "Installation GTA VI détectée.": "card.installationOk",
    "Sélectionnez le runtime dans Runtimes pour enregistrer son empreinte.": "runtime.pinRequired",
    "L’empreinte du runtime diffère de l’empreinte enregistrée.": "runtime.pinMismatch",
  }[message];
  return key ? t(key) : message;
}

async function askClose(reason = "close") {
  if (closeDialogOpen || !$("modal-veil").hidden) return;
  closeDialogOpen = true;
  try {
    const quitting = reason === "quit";
    const pending = openModal({
      title: t(quitting ? "close.quit" : "common.close"),
      html: `<p class="lede">${escapeHtml(t("close.help"))}</p>
             ${dirty || window.hasGraphicsEdits?.() ? `<p>${escapeHtml(t("close.saveDirty"))}</p>` : ""}
             <p><button class="ghost danger" id="dlg-quit" type="button">${escapeHtml(t(quitting ? "close.hide" : "close.quit"))}</button></p>`,
      okLabel: t(quitting ? "close.quit" : "close.hide"),
      cancelLabel: t("common.cancel"),
    });
    document.getElementById("dlg-quit")?.addEventListener("click", () => settleModal(quitting ? "hide" : "quit"));
    const choice = await pending;
    if (choice === "quit" || (quitting && choice === true)) {
      if (preload?.state === "running") { toast(t("close.preloadActive")); return; }
      if (dirty || window.hasGraphicsEdits?.()) await saveSettings(false);
      await invoke("quit_app");
      return;
    }
    if (choice === "hide" || choice === true) {
      await invoke("hide_main");
      toast(t("close.hidden"));
    }
  } catch (error) {
    toast(launcherError(error));
  } finally {
    closeDialogOpen = false;
  }
}

/* ---------- Modales ---------- */

const focusableSelector = 'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [href], [tabindex]:not([tabindex="-1"])';

function settleModal(value) {
  if (!modalResolve) return;
  const resolve = modalResolve;
  modalResolve = null;
  $("modal-veil").hidden = true;
  document.body.classList.remove("modal-open");
  const previous = modalLastFocus;
  modalLastFocus = null;
  if (previous && typeof previous.focus === "function") previous.focus();
  resolve(value);
}

function openModal({ title, html, okLabel = "Confirmer", cancelLabel = "Annuler", danger = false }) {
  return new Promise((resolve) => {
    modalResolve = resolve;
    modalLastFocus = document.activeElement;
    $("modal-title").textContent = title;
    $("modal-body").innerHTML = html;
    $("modal-ok").textContent = okLabel;
    $("modal-cancel").textContent = cancelLabel;
    $("modal-ok").className = "play small" + (danger ? " danger" : "");
    $("modal-veil").hidden = false;
    document.body.classList.add("modal-open");
    requestAnimationFrame(() => {
      const field = $("modal-body").querySelector("[data-autofocus]");
      const target = field || $("modal-ok");
      target.focus();
      if (field && typeof field.select === "function") field.select();
    });
  });
}

async function confirmAction(title, html, okLabel = "Confirmer", danger = false) {
  const result = await openModal({ title, html, okLabel, danger });
  return result === true;
}

$("modal-ok").addEventListener("click", () => {
  const input = $("modal-body").querySelector("input[data-modal-input]");
  if (input) {
    const value = input.value.trim();
    if (!value) { input.focus(); return; }
    settleModal(value);
  } else {
    settleModal(true);
  }
});
$("modal-cancel").addEventListener("click", () => settleModal(null));
$("modal-close").addEventListener("click", () => settleModal(null));
$("modal-veil").addEventListener("mousedown", (event) => { if (event.target === $("modal-veil")) settleModal(null); });
document.addEventListener("keydown", (event) => {
  if ($("modal-veil").hidden) return;
  if (event.key === "Escape") { event.preventDefault(); settleModal(null); return; }
  if (event.key === "Enter") {
    if (event.target.matches("textarea")) return;
    event.preventDefault();
    $("modal-ok").click();
    return;
  }
  if (event.key === "Tab") {
    const items = [...$("modal").querySelectorAll(focusableSelector)].filter((el) => el.offsetParent !== null);
    if (!items.length) return;
    const first = items[0];
    const last = items[items.length - 1];
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
  }
});

/* ---------- Réglages ---------- */

function markDirty() {
  dirty = true;
  $("savebar").hidden = false;
  $("view-settings").querySelector(".tab-content-wrap")?.classList.add("pad-for-savebar");
  updateCommand();
}

function clearDirty() {
  dirty = false;
  editedSettings.clear();
  $("savebar").hidden = true;
  $("view-settings").querySelector(".tab-content-wrap")?.classList.remove("pad-for-savebar");
}

function collectSettings() {
  const out = {};
  for (const key of textFields) out[key] = $(idFor(key)).value.trim();
  out.runtime_sha = out.runtime_path === state?.settings?.runtime_path
    ? state.settings.runtime_sha
    : "";
  for (const key of selectFields) out[key] = $(idFor(key)).value;
  for (const key of checkFields) out[key] = $(idFor(key)).checked ? "1" : "0";
  const seg = document.querySelector('.seg[data-field="data_mode"]');
  out.data_mode = seg?.querySelector("button.on")?.dataset.v || "standard";
  out.profile = state?.settings?.profile || "stable";
  out.onboarding_done = state?.settings?.onboarding_done ?? false;
  out.save_profile_id = state?.settings?.save_profile_id ?? "";
  out.shortcut_path = state?.settings?.shortcut_path ?? "";
  out.monitor = $("monitor-select")?.value ?? state?.settings?.monitor ?? "";
  out.monitor_device = state?.settings?.monitor_device || "";
  out.vice = {
    mode: $("vice-stream").value, pool: Number($("vice-pool").value),
    materials: Number($("vice-buffer").value), workers: Number($("vice-threads").value),
    frame_gen: $("vice-frame").value, shadow_test: $("vice-shadows").value === "1", shadow_medium: $("vice-shadows").value === "2"
  };
  out.schema_version = 4;
  out.f1_profile = profileSettings;
  return out;
}

function fillSettings(settings) {
  const vice = settings.vice || {};
  $("vice-stream").value = vice.mode ?? "adaptive";
  $("vice-pool").value = String(vice.pool ?? 4250);
  $("vice-buffer").value = String(vice.materials ?? 0);
  $("vice-threads").value = String(vice.workers ?? 0);
  $("vice-frame").value = vice.frame_gen ?? "native";
  $("vice-shadows").value = vice.shadow_medium ? "2" : vice.shadow_test ? "1" : "0";
  profileSettings = settings.f1_profile ?? {};
  for (const key of textFields) $(idFor(key)).value = settings[key] ?? "";
  for (const key of selectFields) {
    const select = $(idFor(key));
    if (!select) continue;
    const value = settings[key] ?? "";
    select.querySelector("option[data-saved]")?.remove();
    if (![...select.options].some(option => option.value === value)) {
      const option = new Option(value || "Désactivé", value);
      option.dataset.saved = "true";
      select.add(option);
    }
    select.value = value;
  }
  for (const key of checkFields) {
    const el = $(idFor(key));
    if (el) el.checked = settings[key] === "1";
  }
  const seg = document.querySelector('.seg[data-field="data_mode"]');
  seg?.querySelectorAll("button").forEach((b) => {
    b.classList.toggle("on", b.dataset.v === settings.data_mode);
    b.disabled = Boolean(state?.portable_install) && b.dataset.v === "standard";
  });
  const profile = settings.profile || "stable";
  if ($("profile")) $("profile").value = profile;
  if ($("home-profile")) $("home-profile").value = profile;
  $("storage-hint").textContent = state?.data_root
    ? `${settings.data_mode === "portable" ? "Portable" : "Standard"} : ${state.data_root}`
    : "Dossier de données non disponible";
  $("language-select").value = settings.language === "en" ? "en" : "fr";
  $("bg-animation").checked = settings.bg_animation === "1";
  $("bg-interval").value = settings.bg_interval || "30";
  $("restore-factory-profile").hidden = usesRuntimeManagedCache();
  $("profile-sync-note").textContent = `${t('settings.activeProfile')} : ${profileLabel(profile)}`;
  if ($("side-version") && state?.public_version) $("side-version").textContent = `${state.public_version} · MzzLabs`;
  if (!usesRuntimeManagedCache()) invoke("profile_effective", { settings: state.settings }).then(info => {
    const note = $("profile-sync-note");
    if (!note) return;
    const eff = `${info.effective.s_res}p · DLSS ${info.effective.dlss}`;
    const warn = info.warnings?.length ? ` · ${info.warnings.join(" ")}` : "";
    note.textContent = `${t('settings.activeProfile')} : ${profile} · ${eff}${warn}`;
  }).catch(() => {});
}

function setHint(id, text, ok) {
  const el = $(id);
  if (!el) return;
  el.textContent = text;
  el.style.color = ok === true ? "var(--ok)" : ok === false ? "var(--bad)" : "";
}

let commandTimer = null;
let commandSeq = 0;

function localPlayCommand(s) {
  const game = $("game-exe").textContent && $("game-exe").textContent !== "—"
    ? $("game-exe").textContent
    : (s.game_dir ? s.game_dir + "\\game_scarlett_master.exe" : "<game_scarlett_master.exe>");
  const args = [`Grand Theft Auto VI.exe play "${game}"`];
  if (s.console === "series-s") args.push("--series-s");
  else args.push("--res 1080to1440");
  const dlss = ["off", "dlaa", "quality", "balanced", "performance"].includes(s.dlss) ? s.dlss : "quality";
  args.push(`--dlss ${dlss}`);
  if (s.framegen !== "0") {
    const times = Math.min(6, Math.max(2, parseInt(s.framegen, 10) || 2));
    args.push(`--framegen ${times}`);
  }
  args.push(`--fps ${Math.min(1000, Math.max(1, parseInt(s.fps_cap, 10) || 1000))}`);
  if (["k", "j", "m", "l"].includes(s.dlss_model)) args.push(`--set VICTORY_DLSS_PRESET=${s.dlss_model}`);
  if (s.ray_tracing === "1") args.push(`--set VICTORY_BVH_BUILDER=1`);
  return args.join(" ");
}

function showVicePreview(view) {
  $("vice-panel").hidden = !view;
  if (!view) return;
  const en = document.documentElement.lang === "en";
  const mib = en ? "MiB" : "Mio";
  const cpu = en ? "workers" : "threads";
  $("vice-controls").hidden = !view.stable;
  $("vice-custom").hidden = view.stable;
  $("vice-engine").hidden = !view.adaptive;
  for (const opt of $("vice-stream").options) {
    if (["legacy23", "no_views"].includes(opt.value)) opt.hidden = !(view.rc1 || view.rc2);
    if (["rc1_control", "dispatcher"].includes(opt.value)) opt.hidden = !view.rc2;
  }
  $("vice-next").title = view.hash ? "larp_runtime.dll · SHA-256 " + view.hash : "";
  $("vice-pool").disabled = ["reference", "materials"].includes($("vice-stream").value);
  $("vice-buffer").disabled = ["reference", "memory"].includes($("vice-stream").value);
  const fg = v => v === "off" ? "FG off" : v ? "FG ×" + v.replace("x","") : "";
  $("vice-next").textContent = [view.engine, view.monitor?.replace(/^.*DISPLAY/, en ? "Display " : "Écran "),
    view.scale, view.model, fg(view.fg), view.reflex && "Reflex " + view.reflex,
    (view.workers || "Auto") + " " + cpu,
    (view.rc1 || view.rc2) && view.stable && ($("vice-stream").selectedOptions[0]?.textContent || view.mode),
    view.pool && (en ? "Limit " : "Plafond ") + view.pool + " " + mib,
    (view.rc1 || view.rc2) && "DLL " + view.hash.slice(0, 10)].filter(Boolean).join(" · ");
  const last = view.last;
  const reasons = en ? {disabled:"disabled", clamp:"safety lock", headroom_or_limit:"memory or limit", ceiling:"limit", reduced:"reduced"}
    : {disabled:"désactivé", clamp:"verrou de sécurité", headroom_or_limit:"marge mémoire ou limite", ceiling:"plafond atteint", reduced:"réduit"};
  $("vice-last").textContent = (last && [
    last.fg && (en ? "Startup " : "Départ ") + fg(last.fg),
    last.observed_fg && (en ? "Last frame " : "Dernière image ") + fg(last.observed_fg),
    last.workers && last.workers + " " + cpu,
    last.pool && "Streaming " + (last.base ? last.base + " → " : "") + last.pool + " " + mib,
    last.asked && (en ? "Requested " : "Demandé ") + last.asked + " " + mib,
    reasons[last.reason]].filter(Boolean).join(" · ")) ||
    (en ? "No measurements for this runtime." : "Aucun relevé pour ce moteur.");
}

function updateCommand() {
  if (!state || !$("launch-command")) return;
  const s = collectSettings();
  $("launch-command").textContent = localPlayCommand(s);
  clearTimeout(commandTimer);
  const seq = ++commandSeq;
  if (document.body.dataset.section !== "settings" || !$("tab-avance").classList.contains("active")) return;
  commandTimer = setTimeout(async () => {
    try {
      const preview = await invoke("launch_preview", { settings: s });
      if (seq !== commandSeq) return;
      $("launch-command").textContent = preview.command;
      const f1 = preview.f1_imported?.length ? ` · ${preview.f1_imported.length} valeur(s) F1 à importer` : "";
      $("launch-command").title = preview.vice_preview ? preview.menu_file : "F1 · " + preview.menu_file + f1;
      showVicePreview(preview.vice_preview);
    } catch (error) {
      if (seq === commandSeq) {
        showVicePreview(null);
        $("launch-command").title = String(error);
      }
    }
  }, 300);
}

function isGameActive() {
  return gameRunning || Date.now() < launchGraceUntil;
}

/* ---------- Cartes accueil ---------- */

function updateShaderCard() {
  const managed = usesRuntimeManagedCache();
  $("home-preparation").hidden = managed || !state?.runtime?.valid;

  if (managed) {
    $("check-shaders").textContent = t("runtime.cacheManaged");
    $("ico-shaders").className = "status-icon";
    return;
  }
  const title = document.querySelector("#home-preparation header b");
  if (title) title.textContent = t('home.preparation');
  const view = preparationView(preload);
  const icon = $("ico-shaders");
  $("check-shaders").textContent = view.cacheLabel;
  $("home-prep-status").textContent = view.label;
  $("home-prep-counts").textContent = view.counts;
  $("home-prep-eta").textContent = view.eta;
  icon.className = "status-icon " + (view.verified ? "ok" : view.failed ? "bad" : "warn");
  $("home-preparation").hidden ||= view.verified && !view.running;
  $("home-preparation").classList.toggle("verified", view.verified);
  paintPreparationProgress("shader", view);
}

function launcherPhase() {
  // The Larp runtime owns its cache: no Darner receipt, no host library and
  // no preparation step stands between the player and JOUER.
  if (isGameActive()) return "running";
  if (!state?.game?.valid) return "no_game";
  if (!state?.runtime?.valid) return "runtime_missing";
  if (usesRuntimeManagedCache()) return "runtime_managed";
  if (preload?.state === "running") return "preparing";
  if (preload?.state === "failed") return "error";
  const base = state?.launcher?.phase;
  const libraryReady = preload?.library_present === true || Number(preload?.library_ready || 0) > 0;
  // A cache without its host pipeline library is not playable: the title
  // would compile thousands of pipelines in its first frames. The canonical
  // state already requires the library; this also covers a stale snapshot.
  if (base === "ready_partial" && !libraryReady) return "cache_missing";
  if (base === "ready" || base === "ready_partial" || base === "running" || base === "updating" || base === "error") return base;
  // The canonical state can lag one refresh behind the real cache. A cache
  // with translated shaders and a host pipeline library is playable even when
  // no recipe book exists yet.
  if (cache?.exists && cache.files > 0 && libraryReady) {
    return state?.launcher?.cache_verified ? "ready" : "ready_partial";
  }
  return base || (state?.game?.valid ? (state?.runtime?.valid ? "cache_missing" : "runtime_missing") : "no_game");
}

function phaseInfo(phase) {
  const en = document.documentElement.lang === "en";
  switch (phase) {
    case "no_game": return { label: en ? "NO GAME INSTALLED" : "JEU ABSENT", detail: en ? "Locate your existing Grand Theft Auto VI installation. The launcher never downloads game content." : "Localise ton installation existante de Grand Theft Auto VI. Le launcher ne télécharge aucun contenu de jeu.", tone: "bad", action: en ? "LOCATE GAME" : "LOCALISER LE JEU" };
    case "runtime_missing": return { label: en ? "GAME DETECTED" : "JEU DÉTECTÉ", detail: en ? "A compatible runtime is required before playing." : "Un runtime compatible est nécessaire avant de jouer.", tone: "warn", action: en ? "INSTALL RUNTIME" : "INSTALLER LE RUNTIME" };
    case "cache_missing": return { label: en ? "RUNTIME READY" : "RUNTIME PRÊT", detail: en ? "Graphic preparation is still required." : "La préparation graphique reste à effectuer.", tone: "warn", action: en ? "PREPARE" : "PRÉPARER" };
    case "preparing": return { label: en ? "PREPARING" : "PRÉPARATION", detail: en ? "Shaders and pipelines are being prepared." : "Préparation des shaders et pipelines en cours.", tone: "warn", action: en ? "PREPARING…" : "PRÉPARATION…" };
    case "runtime_managed": return { label: en ? "PLAYABLE" : "JOUABLE", detail: en ? "Shaders and pipelines are prepared by the runtime." : "Le runtime gère la préparation des shaders et pipelines.", tone: "ok", action: en ? "PLAY" : "JOUER" };
    case "ready_partial": return { label: en ? "READY · PARTIAL" : "PRÊT · PARTIEL", detail: en ? "Game and runtime are ready; graphic coverage is partial and the cache is not certified." : "Jeu et runtime prêts ; la couverture graphique est partielle et le cache n’est pas certifié.", tone: "warn", action: en ? "PLAY" : "JOUER" };
    case "running": return { label: en ? "GAME RUNNING" : "JEU EN COURS", detail: en ? "The launcher keeps the session and logs." : "Le launcher suit la session et les journaux.", tone: "ok", action: en ? "RUNNING" : "EN COURS" };
    case "updating": return { label: en ? "UPDATING" : "MISE À JOUR", detail: en ? "An update is being staged." : "Une mise à jour est en préparation.", tone: "warn", action: en ? "UPDATING…" : "MISE À JOUR…" };
    case "error": return { label: en ? "ERROR" : "ERREUR", detail: en ? "The last operation failed. Open the logs." : "La dernière opération a échoué. Ouvre les journaux.", tone: "bad", action: en ? "RETRY" : "RÉESSAYER" };
    default: return { label: en ? "READY" : "PRÊT", detail: en ? "Game and runtime are ready." : "Jeu et runtime prêts.", tone: "ok", action: en ? "PLAY" : "JOUER" };
  }
}

async function locateGame() {
  try {
    const folder = await invoke("pick_game_folder");
    if (!folder) return;
    $("game-dir").value = folder;
    state.game = await invoke("detect_game_cmd", { path: folder });
    state.settings.game_dir = folder;
    await saveSettings(false);
    await refreshAll();
    toast("Dossier du jeu adopté, aucun fichier copié.");
  } catch (error) { toast(`Jeu : ${error?.message ?? error}`); }
}


/* ---------- Runtime Mzz Engine : installation et adoption ---------- */

let runtimeInstallTimer = null;
let runtimeInstallScope = "page";
let defaultRuntime = null;
let runtimeCandidates = [];

function runtimeInstallPercent(status) {
  if (typeof status?.percent === "number") return Math.max(0, Math.min(100, status.percent));
  if (status?.total) return Math.max(0, Math.min(100, (status.current / status.total) * 100));
  return 0;
}

function paintRuntimeInstall(status, scope = runtimeInstallScope) {
  const running = status?.state === "running";
  const done = status?.state === "done";
  const failed = status?.state === "failed";
  const percent = runtimeInstallPercent(status || {});
  const text = status?.error || status?.message || "—";
  if (scope === "home") {
    const box = $("home-runtime-progress");
    if (!box) return;
    box.hidden = !status || status.state === "idle" || status.state === "cancelled";
    $("home-runtime-bar").style.width = `${percent}%`;
    $("home-runtime-label").textContent = text;
    $("home-runtime-cancel").hidden = !running;
  } else if (scope === "wizard") {
    const box = $("w-runtime-progress");
    if (!box) return;
    box.hidden = !status || status.state === "idle" || status.state === "cancelled";
    $("w-runtime-bar").style.width = `${percent}%`;
    $("w-runtime-progress-label").textContent = text;
    $("w-runtime-cancel").hidden = !running;
    $("w-runtime-status").textContent = text;
    $("w-runtime-status").style.color = done ? "var(--ok)" : failed ? "var(--bad)" : "";
    $("w-install-runtime").disabled = running;
  } else {
    $("rt-install-panel").hidden = !status || status.state === "idle";
    $("rt-install-bar").style.width = `${percent}%`;
    $("rt-install-message").textContent = status?.message || "—";
    $("rt-install-detail").textContent = status?.error || (status?.total
      ? `${mb(status.current)} / ${mb(status.total)}` : "—");
    $("rt-install-badge").textContent = running ? "EN COURS" : done ? "INSTALLÉ" : failed ? "ÉCHEC" : "—";
    $("rt-install-cancel").hidden = !running;
  }
}

async function pollRuntimeInstall() {
  clearTimeout(runtimeInstallTimer);
  let status;
  try { status = await invoke("runtime_install_status"); }
  catch {
    runtimeInstallTimer = setTimeout(pollRuntimeInstall, 800);
    return;
  }
  paintRuntimeInstall(status, runtimeInstallScope);
  if (status.state === "running") {
    runtimeInstallTimer = setTimeout(pollRuntimeInstall, 500);
    return;
  }
  busy = false;
  if (status.state === "done") {
    try { state = await invoke("stabilize_runtime"); }
    catch (error) { toast(`Renderer stable : ${String(error?.message ?? error)}`); }
    await refreshAll();
    await refreshRuntimes();
    paintRuntimeSelect();
    if (runtimeInstallScope === "wizard") {
      $("w-runtime-path").value = state?.settings?.runtime_path || "";
      setWizardStep(3);
    }
    toast(status.message || "Runtime installé et activé.");
  } else if (status.state === "failed") {
    toast(`Runtime : ${status.error || "installation échouée"}`);
  }
  updateHome();
}

async function startRuntimeInstall(scope = "page") {
  if (busy) return;
  runtimeInstallScope = scope;
  busy = true;
  updateHome();
  paintRuntimeInstall({ state: "running", message: "Préparation…", percent: 0 }, scope);
  try {
    const status = await invoke("runtime_install_start");
    paintRuntimeInstall(status, scope);
    pollRuntimeInstall();
  } catch (error) {
    busy = false;
    updateHome();
    const message = String(error?.message ?? error);
    toast(`Runtime : ${message}`);
    paintRuntimeInstall({ state: "failed", error: message }, scope);
  }
}

async function loadDefaultRuntime() {
  try { defaultRuntime = await invoke("default_runtime_info"); }
  catch (error) { defaultRuntime = { available: false, error: String(error?.message ?? error) }; }
  const meta = $("w-runtime-default-meta");
  if (meta) {
    meta.textContent = defaultRuntime.available
      ? `${defaultRuntime.version} · ${(defaultRuntime.size / 1048576).toFixed(1)} Mo · SHA ${defaultRuntime.sha256.slice(0, 12)}… · ${defaultRuntime.publisher_release ? "publication officielle" : "signé"}`
      : `Indisponible : ${defaultRuntime.error || "manifeste inaccessible"}`;
  }
  const button = $("w-install-runtime");
  if (button) button.disabled = !defaultRuntime.available;
  return defaultRuntime;
}

async function discoverRuntimes() {
  try { runtimeCandidates = await invoke("runtime_discover"); } catch { runtimeCandidates = []; }
  const candidate = runtimeCandidates.find(item => item.compatible && item.path !== state?.settings?.runtime_path);
  const card = $("w-runtime-found");
  if (card) {
    card.hidden = !candidate;
    if (candidate) {
      $("w-runtime-found-meta").textContent = `${candidate.version} · SHA ${candidate.sha256.slice(0, 12)}… · ${candidate.message}`;
      $("w-adopt-runtime").dataset.path = candidate.path;
    }
  }
  return runtimeCandidates;
}

async function adoptRuntimeCandidate(path) {
  const candidate = runtimeCandidates.find(item => item.path === path);
  if (!candidate) { toast("Runtime introuvable."); return false; }
  if (!candidate.compatible) { toast(candidate.message || "Runtime incompatible."); return false; }
  const ok = await confirmAction("Adopter ce runtime", `<p><b>${escapeHtml(candidate.version)}</b></p><p class="mono">${escapeHtml(candidate.path)}</p><p>SHA-256 <span class="mono">${escapeHtml(candidate.sha256)}</span></p><p class="modal-note">${escapeHtml(candidate.message)} Aucun fichier n’est copié ; le runtime reste à son emplacement.</p>`, "Adopter");
  if (!ok) return false;
  try {
    const input = collectSettings();
    input.runtime_path = candidate.path;
    input.runtime_sha = candidate.sha256;
    state = await invoke("save_settings", { settings: input, registerRuntime: true, editedFields: [...editedSettings] });
    fillSettings(state.settings);
    await refreshAll();
    await refreshRuntimes();
    toast("Runtime adopté et activé.");
    return true;
  } catch (error) { toast(String(error?.message ?? error)); return false; }
}

async function offerRuntimeImport(error) {
  const message = error || "Le manifeste signé est inaccessible.";
  const go = await confirmAction("Runtime indisponible", `<p>${escapeHtml(message)}</p><p class="modal-note">Tu peux réessayer, ou installer une archive locale de Mzz Engine. Aucun fichier n’est exécuté avant vérification du manifeste interne et de ton accord.</p>`, "Importer une archive");
  if (go) {
    showSection("runtimes");
    await importRuntimeArchive("page");
  }
}

async function installRuntimeFromHome() {
  if (busy) return;
  const info = defaultRuntime || await loadDefaultRuntime();
  if (!info.available) { await offerRuntimeImport(info.error); return; }
  await startRuntimeInstall("home");
}

async function installRuntimeFromPage() {
  if (busy) return;
  const info = defaultRuntime || await loadDefaultRuntime();
  if (!info.available) { await offerRuntimeImport(info.error); return; }
  await startRuntimeInstall("page");
}

async function importRuntimeArchive(scope = "page") {
  const path = await invoke("pick_runtime_archive").catch(() => null);
  if (!path) return false;
  const ok = await confirmAction("Installer un runtime Windows", `<p>Fichier : <span class="mono">${escapeHtml(path)}</span></p><p class="modal-note">Sélectionne un ZIP Windows complet ou un exécutable autonome compatible. Le launcher conserve le binaire et son empreinte dans la bibliothèque.</p>`, "Installer", true);
  if (!ok) return false;
  const activateNow = scope === "wizard" || !state?.runtime?.valid;
  const buttons = ["rt-import", "w-browse-runtime"].map(id => $(id)).filter(Boolean);
  for (const button of buttons) button.disabled = true;
  toast("Vérification et installation du runtime…");
  try {
    const record = await invoke("runtime_install_archive", { source: path, signature: null, activateNow });
    await refreshAll();
    await refreshRuntimes();
    fillSettings(state.settings);
    toast("Runtime " + record.version + (activateNow ? " installé et activé." : " installé. Sélectionne-le dans Runtimes installés."));
    if (scope === "wizard") setWizardStep(3);
    return true;
  } catch (error) { toast(`Runtime : ${error?.message ?? error}`); return false; }
  finally { for (const button of buttons) button.disabled = false; }
}

function updateHome() {
  if (!state) return;
  const gameOk = Boolean(state.game.valid);
  const runOk = Boolean(state.runtime.valid);
  const active = isGameActive();
  const cacheOk = Boolean(cache && cache.exists && cache.files > 0);

  $("check-game").textContent = gameOk ? t('card.installationOk') : t('card.installationBad');
  $("ico-game").className = "status-icon " + (gameOk ? "ok" : "warn");

  $("check-runtime").textContent = runOk
    ? t('card.runtimeOk')
    : (state.settings.runtime_path ? (state.runtime.message ? launcherError(state.runtime.message) : t('card.runtimeBad')) : "Runtime à installer");
  $("check-runtime").hidden = runOk || !state.settings.runtime_path;
  const current = activeRuntime();
  $("rt-card-name").textContent = current ? runtimeLabel(current) :
    (state.settings.runtime_path ? t("runtime.recorded") : t("runtime.none"));

  $("game-exe").textContent = gameOk ? state.game.exe : "—";
  $("runtime-sha").textContent = runOk ? state.runtime.sha256 : "—";
  $("game-status").textContent = gameOk ? t("card.installationOk") : launcherError(state.game.message);
  $("runtime-status").textContent = runOk ? t("card.runtimeOk") : launcherError(state.runtime.message);
  if ($("runtime-title-label")) $("runtime-title-label").textContent = current ? runtimeLabel(current) : "Mzz Engine";
  $("data-root").textContent = state.data_root;
  $("config-path").textContent = state.config_path;
  $("cache-status").textContent = cache ? `${num(cache.files)} fichiers · ${mb(cache.bytes)} · ${cache.backups} sauvegarde(s)` : "—";
  const candidate = !usesRuntimeManagedCache() && cacheCandidates.find(item => item.compatible && !item.active && !cache?.book_merged);
  const candidateRow = $("cache-candidate-row");
  if (candidateRow) candidateRow.hidden = !candidate;
  if (candidate) {
    const path = candidate.path.replace(/^.*runtime-caches[\/]/, "");
    const bookBytes = Number(candidate.book_bytes || 0);
    const size = bookBytes > 0 ? `${(bookBytes / 1048576).toFixed(0)} Mo de recettes` : `${((candidate.bytes || 0) / 1073741824).toFixed(2)} Go`;
    $("cache-candidate").textContent = `${candidate.cache_sha.slice(0, 12)}… · ${size} · ${candidate.files} fichiers · ${candidate.verified ? "vérifié" : "non certifié"} · ${path}`;
    $("cache-candidate").title = candidate.path;
  }
  const homeCandidate = $("home-cache-candidate");
  if (homeCandidate) {
    homeCandidate.hidden = !candidate;
    if (candidate) {
      const bookBytes = Number(candidate.book_bytes || 0);
      const size = bookBytes > 0 ? `${(bookBytes / 1048576).toFixed(0)} Mo` : "recettes";
      $("home-cache-candidate-label").textContent = `${size} compatibles avec ce cache · les shaders actuels sont conservés. Une préparation complète fabriquera les PSO.`;
      $("home-adopt-book").dataset.path = candidate.path;
    }
  }
  $("cache-backups").textContent = cache ? `${cache.backups} sauvegarde(s)` : "—";
  $("clear-cache").disabled = busy || active || !cacheOk;
  $("saves-status").textContent = saves?.files ? `${num(saves.files)} fichiers · ${dateOf(saves.modified)} · ${saves.path}` : t('saves.none');
  $("shader-last-run").textContent = preload?.started_unix ? `${dateOf(preload.started_unix)} · ${preparationView(preload).label}` : t("preload.idle");
  $("shader-last-run").title = preload?.log ?? "";


  const phase = launcherPhase();
  const info = phaseInfo(phase);
  const canAct = !busy && !closing && !verifying && !active && preload?.state !== "running";
  $("play").disabled = !canAct || phase === "preparing" || phase === "updating";
  const homeRuntime = $("home-runtime");
  if (homeRuntime) homeRuntime.disabled = busy || active || preload?.state === "running";
  const homeProfile = $("home-profile");
  if (homeProfile) {
    homeProfile.closest("label").hidden = !runOk || !state.profiles?.length;
    homeProfile.disabled = busy || active || preload?.state === "running";
  }
  $("play").classList.toggle("running", active);
  $("play-label").textContent = active ? t('status.running') : info.action;
  $("stop-game").hidden = !active;
  $("stop-game").disabled = busy || !active;
  if (active) $("play-reason").textContent = t("home.gameRunning");
  else if (busy) $("play-reason").textContent = t("status.starting");
  else if (runtimeFailure) $("play-reason").textContent = runtimeFailure;
  else $("play-reason").textContent = info.detail;
  $("play-reason").hidden = !active && !busy && !runtimeFailure && ["ready", "ready_partial", "runtime_managed"].includes(phase);

  updateShaderCard();
  renderRuntimeBadges("home");
  if (!runtimeEntries.length) paintRuntimeSelect();
}

/* ---------- Chargements ---------- */

async function refreshCache() {
  try { cache = await invoke("cache_status"); } catch { cache = null; }
  try { cacheCandidates = await invoke("cache_candidates"); } catch { cacheCandidates = []; }
}

async function refreshSaves() {
  try { saves = await invoke("saves_status"); } catch { saves = null; }
}

async function refreshContainers() {
  try { containers = await invoke("save_containers"); } catch { containers = []; }
}

async function refreshSession(logPath = null) {
  try { session = await invoke("session_stats", { logPath }); } catch { session = null; }
}

async function refreshProgress() {
  try { progress = await invoke("progress_status"); } catch { progress = null; }
}

/* Certification matrix: numbers, denominators and date, never a bare 100 %. */
async function refreshCertification() {
  const set = (id, text) => { const el = $(id); if (el) el.textContent = text; };
  try {
    const cert = await invoke("shader_certification");
    const shaders = cert.shaders || {};
    const pipes = cert.pipelines || {};
    const total = (shaders.translated || 0) + (shaders.refused || 0);
    const refused = (shaders.refusals || []).map((r) => r.hash).join(", ");
    set("cert-translation", `${num(shaders.translated)} / ${num(total)} hashes traduits` +
      (shaders.refused ? ` · ${num(shaders.refused)} refus${refused ? ` (${refused})` : ""}` : " · aucun refus"));
    set("cert-validation", `DXIL ${shaders.dxil || "—"} · GPU ${shaders.gpu || "—"} · visuel ${shaders.visual || "—"}`);
    set("cert-pipelines", `reçu ${num(pipes.persisted)} / ${num(pipes.target)} · ${num(pipes.recipes)} recettes` +
      ` · runtime ${(pipes.receipt_runtime || "—").slice(0, 12)}${pipes.receipt_verified ? " vérifié" : " non vérifié"}`);
    const runAt = cert.run_at ? new Date(cert.run_at).toLocaleString(locale()) : "date inconnue";
    set("cert-runtime", `run du ${runAt} : ${num(pipes.loaded)} chargés · ${num(pipes.made)} créés · pic de file ${num(pipes.waiting_peak)}`);
    const when = cert.generated_at ? new Date(cert.generated_at).toLocaleString(locale()) : "—";
    const translator = (cert.translator || "—").split(" ")[0].slice(0, 12);
    set("cert-measure", `${when} · runtime ${(cert.runtime_sha || "—").slice(0, 12)} · traducteur ${translator} · ${cert.source || "—"}${cert.stale ? " · mesuré sur un autre runtime" : ""}`);
  } catch {
    for (const id of ["cert-translation", "cert-validation", "cert-pipelines", "cert-measure"]) set(id, "Aucune certification mesurée.");
  }
}

let artworkLoaded = false;
async function applyArtwork(force = false) {
  if (artworkLoaded && !force) return;
  try {
    const art = await invoke("artwork_state");
    window.mzzArtwork = art;
    $("cover-local").src = art.cover || "assets/cover-mzz.svg";
    $("side-game-icon").src = art.game_icon || art.cover || "assets/cover-mzz.svg";
    $("trophies-art").src = art.game_icon || art.cover || "assets/cover-mzz.svg";
    for (const img of document.querySelectorAll("img[data-pack-art]")) {
      const image = art[img.dataset.packArt];
      if (image) { img.src = image; img.hidden = false; }
      const fallback = img.nextElementSibling;
      if (fallback) fallback.hidden = Boolean(image);
    }
    if (art.background) document.documentElement.style.setProperty("--wallpaper-image", `url("${art.background}")`);
    else document.documentElement.style.removeProperty("--wallpaper-image");
    if ($("art-cover-name")) $("art-cover-name").textContent = art.cover_name || "Composition MzzLabs par défaut";
    if ($("art-bg-name")) $("art-bg-name").textContent = art.background_name || "Fond MzzLabs par défaut";
    artworkLoaded = true;
  } catch { /* l’apparence par défaut reste affichée */ }
}

async function refreshAll() {
  await window.splashStep?.("Lecture de la configuration…");
  state = await invoke("load_state");
  try {
    const defaultUrl = await invoke("update_default_url");
    if ($("update-url") && !$("update-url").dataset.userEdited) $("update-url").value = defaultUrl;
  } catch {}
  window.mzzApplyLanguage?.(state.settings.language === "en" ? "en" : "fr");
  if (!updateCheckStarted) {
    updateCheckStarted = true;
    startupUpdate = checkForUpdates({ silent: true });
    refreshRuntimeFeed();
  }
  await window.splashStep?.("Vérification des caches, sauvegardes et profils…");
  await Promise.all([refreshCache(), refreshSaves(), refreshPreparation(false)]);
  if (document.body.dataset.section === "settings" && $("tab-avance").classList.contains("active")) refreshCertification();
  await window.splashStep?.("Vérification des runtimes et des écrans…");
  await Promise.all([refreshRuntimes(false), refreshHomeProgress(), refreshRuntimeUi(false)]);
  await refreshMonitors(false);
  await window.splashStep?.("Préparation de l’interface…");
  populateProfiles(state.profiles);
  await window.bootMark?.("profiles_done");
  fillSettings(state.settings);
  await window.bootMark?.("settings_done");
  await applyArtwork();
  await window.bootMark?.("artwork_done");
  updateHome();
  updateCommand();
  renderRuntimePage();
  renderMonitors();
  try {
    renderTrophies();
  } catch (error) {
    try {
      await window.__TAURI__?.core?.invoke("client_log", {
        level: "error", component: "ui", event: "render_trophies_error",
        context: { message: String(error?.message || error), stack: String(error?.stack || "") },
      });
    } catch {}
  }
  renderSessionStats();
  await window.bootMark?.("ui_prepare_done");
}

function profileLabel(name) {
  const label = name === "stable" ? "Stable" : name;
  const runtime = activeRuntime();
  return runtime ? label + " (" + runtimeLabel(runtime) + ")" : label;
}

function populateProfiles(profiles) {
  const current = state?.settings?.profile || $("profile").value || "stable";
  const available = profiles?.length ? profiles : ["stable"];
  for (const id of ["profile", "home-profile"]) {
    const el = $(id);
    if (!el) continue;
    const label = id === "home-profile" ? name => name === "stable" ? "Stable" : name : profileLabel;
    el.replaceChildren(...available.map(name => new Option(label(name), name)));
    if (!available.includes(current)) {
      const missing = new Option(label(current) + " · indisponible", current);
      missing.disabled = true;
      el.add(missing);
    }
  }
  $("profile").value = current;
  if ($("home-profile")) $("home-profile").value = $("profile").value;
  const editor = $("graphics-edit-profile");
  if (editor) {
    const previous = editor.value;
    editor.replaceChildren(...available.map(name => new Option(profileLabel(name), name)));
    editor.value = available.includes(previous) ? previous : current;
  }
}

async function saveSettings(showMessage = true) {
  await window.saveGraphicsEdits?.();
  const input = collectSettings();
  const next = await invoke("save_settings", { settings: input, editedFields: [...editedSettings] });
  state = next;
  populateProfiles(state.profiles);
  fillSettings(state.settings);
  await Promise.all([refreshCache(), refreshSaves(), refreshContainers(), refreshSession()]);
  updateHome();
  clearDirty();
  if (next.settings_conflicts.length) toast(t("settings.f1Conflict", { fields: next.settings_conflicts.join(", ") }));
  else if (showMessage) toast(t("settings.saved"));
}

async function changeGraphicsProfile(name, create = false) {
  try {
    await saveSettings(false);
    await invoke("select_graphics_profile", { name, create });
    await refreshAll();
    await window.refreshGraphics?.();
    $("graphics-edit-profile").value = name;
    await refreshProfileEditor();
      $("profile-sync-note").textContent = `${t('settings.activeProfile')} : ${profileLabel(name)}`;
  } catch (error) {
    populateProfiles(state?.profiles);
    toast(String(error?.message ?? error));
  }
}

for (const id of ["profile", "home-profile"]) {
  const el = $(id);
  if (el) el.addEventListener("change", event => changeGraphicsProfile(event.target.value));
}
$("restore-factory-profile").addEventListener("click", async () => {
  const name = $("profile").value;
  const ok = await confirmAction("Restaurer le profil d’usine", `<p>Le profil <b>${escapeHtml(name)}</b> sera remplacé par sa version d’usine.</p><p class="modal-note">Une copie .bak du profil actuel est conservée.</p>`, "Restaurer");
  if (!ok) return;
  try {
    await invoke("restore_factory_profile", { name });
    await refreshAll();
    toast("Profil d’usine restauré.");
  } catch (error) { toast(String(error?.message ?? error)); }
});
$("import-shared-profile").addEventListener("click", async () => {
  try {
    const name = await invoke("import_shared_profile");
    if (name) {
      await refreshAll();
      toast("Profil " + name + " importé. Sélectionne-le dans le menu des profils.");
    }
  } catch (error) { toast(launcherError(error)); }
});
$("export-shared-profile").addEventListener("click", async () => {
  try {
    const profileName = $("graphics-editor-select").hidden ? null : $("graphics-edit-profile").value;
    if (await invoke("export_shared_profile", { profileName })) toast("Profil exporté.");
  } catch (error) { toast(launcherError(error)); }
});

$("new-graphics-profile").addEventListener("click", async () => {
  await copyGraphicsProfile(state?.settings?.profile || "stable", true);
});

let profileEditorRead = 0;
let nativeUpscaling = { upscaler: "", scale: "" };
let scaleEdited = false;
const renderScales = { native: 1, "ultra quality": .77, quality: 2 / 3, balanced: .58, performance: .5, "ultra performance": 1 / 3 };

function showRenderScale() {
  const method = $("graphics-vodka-preset").value || nativeUpscaling.upscaler;
  const scale = $("graphics-scale").value;
  const ratio = renderScales[scale];
  const size = $("graphics-output").value.split("x").map(Number);
  $("graphics-scale").disabled = !method || method === "off";
  $("graphics-scale-preview").textContent = method === "off"
    ? "TAAU du jeu. L’échelle dépend du titre."
    : ratio && size.length === 2 ? `Rendu estimé à ${size.map(side => Math.round(side * ratio)).join(" × ")} avant mise à l’échelle.`
    : "La valeur actuelle est conservée.";
}

$("graphics-output").addEventListener("change", showRenderScale);
$("graphics-scale").addEventListener("change", () => { scaleEdited = true; showRenderScale(); });
$("graphics-vodka-preset").addEventListener("change", () => {
  if (!scaleEdited) $("graphics-scale").value = $("graphics-vodka-preset").value ? "quality" : nativeUpscaling.scale;
  showRenderScale();
});
const profileEditorFields = {
  console: "graphics-console", resolution: "graphics-output", dlss_preset: "graphics-model",
  rt: "graphics-rt", vsync: "graphics-vsync",
  hide_pipeline_banner: "graphics-hide-pipeline",
};

async function refreshProfileEditor() {
  const request = ++profileEditorRead;
  const name = $("graphics-edit-profile").value;
  $("graphics-editor-save").disabled = true;
  const result = await invoke("graphics_editor", { name }).catch(() => null);
  if (request !== profileEditorRead) return;
  for (const id of ["graphics-active-panel", "graphics-editor-panel", "graphics-editor-select"]) {
    $(id).hidden = !result;
  }
  if (!result) return;
  for (const [field, id] of Object.entries(profileEditorFields)) {
    const control = $(id);
    if (control.type === "checkbox") {
      control.checked = result.launch[field];
    } else {
      const value = result.launch[field] ?? "";
      if (!Array.from(control.options).some(option => option.value === value)) {
        control.add(new Option(value, value));
      }
      control.value = value;
    }
  }
  const labels = { off: "TAAU du jeu", dlss: "DLSS", fsr: "FSR", xess: "XeSS" };
  $("graphics-vodka-preset").replaceChildren(
    new Option("Conserver le réglage F10", ""),
    ...result.upscalers.map(value => new Option(labels[value], value)),
  );
  $("graphics-model").disabled = !result.upscalers.includes("dlss");
  nativeUpscaling = result;
  scaleEdited = false;
  $("graphics-console-preset").value = "";
  $("graphics-scale").value = renderScales[result.scale] ? result.scale : "";
  showRenderScale();
  $("graphics-editor-save").disabled = false;
}

$("graphics-edit-profile").addEventListener("change", refreshProfileEditor);
async function copyGraphicsProfile(source, creating = false) {
  const name = await openModal({
    title: creating ? "Créer un profil depuis le profil actif" : "Dupliquer un profil",
    html: '<input type="text" data-modal-input data-autofocus aria-label="Nom du profil" maxlength="40">',
    okLabel: creating ? "Créer" : "Dupliquer",
  });
  if (typeof name !== "string" || !name.trim()) return;
  try {
    await invoke("duplicate_graphics_profile", { source, name: name.trim() });
    await refreshAll();
    $("graphics-edit-profile").value = name.trim();
    await refreshProfileEditor();
    toast(creating ? "Profil créé." : "Profil dupliqué.");
  } catch (error) { toast(launcherError(error)); }
}

$("graphics-duplicate-profile").addEventListener("click", () => copyGraphicsProfile($("graphics-edit-profile").value));

$("graphics-console-preset").addEventListener("change", event => {
  const console = event.target.value;
  if (console) $("graphics-console").value = console === "ps5-pro" ? "series-x" : console;
});
$("graphics-console").addEventListener("change", () => { $("graphics-console-preset").value = ""; });
$("graphics-editor-form").addEventListener("submit", async event => {
  event.preventDefault();
  const button = $("graphics-editor-save");
  button.disabled = true;
  const launch = Object.fromEntries(Object.entries(profileEditorFields).map(([field, id]) => {
    const control = $(id);
    return [field, control.type === "checkbox" ? control.checked : control.value];
  }));
  try {
    await invoke("save_graphics_editor", {
      name: $("graphics-edit-profile").value, launch, consolePreset: $("graphics-console-preset").value || null, preset: $("graphics-vodka-preset").value || null,
      scale: !$("graphics-scale").disabled && (scaleEdited || $("graphics-vodka-preset").value) ? $("graphics-scale").value || null : null,
    });
    await refreshProfileEditor();
    toast("Profil enregistré.");
  } catch (error) { toast(launcherError(error)); }
  finally { button.disabled = false; }
});

function switchTab(name) {
  document.querySelectorAll(".tab").forEach((tab) => tab.classList.toggle("active", tab.dataset.tab === name));
  document.querySelectorAll(".tab-pane").forEach((pane) => pane.classList.toggle("active", pane.id === "tab-" + name));
  const wrap = $("view-settings").querySelector(".tab-content-wrap");
  if (wrap) wrap.scrollTop = 0;
  if (name === "avance") {
    updateCommand();
    refreshCertification();
  }
  if (name === "profil") {
    window.refreshGraphics?.();
    refreshProfileEditor();
  }
}

function goSettings(tab = "installation") {
  showSection("settings");
  switchTab(tab);
}

/* ---------- Navigation ---------- */

const SECTIONS = {
  home: { view: "view-home", crumb: "nav.home" },
  runtimes: { view: "view-runtimes", crumb: "nav.runtimes" },
  saves: { view: "view-saves", crumb: "nav.data" },
  mods: { view: "view-mods", crumb: "nav.mods" },
  ultimate: { view: "view-ultimate", crumb: "nav.ultimate" },
  achievements: { view: "view-achievements", crumb: "nav.achievements" },
  settings: { view: "view-settings", crumb: "nav.settings" },
};

function showSection(section, { initial = false, anchor = null } = {}) {
  const target = SECTIONS[section] ? section : "home";
  document.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.section === target && b.id !== "side-game"));
  for (const [name, info] of Object.entries(SECTIONS)) {
    const view = $(info.view);
    if (view) view.hidden = name !== target;
  }
  document.body.dataset.section = target;
  $("crumb").textContent = t(target === "home" ? "home.crumb" : SECTIONS[target].crumb);
  closeDrawers();
  closeMoreMenu();
  if (target === "runtimes") {
    refreshRuntimes();
    refreshHomeProgress();
    refreshCommunityCatalog();
    const loading = refreshGraphicsLibraries();
    if (anchor) loading.finally(() => {
      if (document.body.dataset.section !== target) return;
      anchor.focus({ preventScroll: true });
      anchor.scrollIntoView({ block: "start" });
    });
  }
  if (target === "home" && !initial) refreshHomeProgress();
  if (target === "settings" && $("tab-avance").classList.contains("active")) updateCommand();
  if (target === "saves") refreshSavesPage();
  if (target === "mods") refreshMods();
  if (target === "achievements") refreshAchievements();
  if (target === "ultimate") refreshUltimate();
}

document.querySelectorAll(".nav-item[data-section]").forEach((button) => {
  button.addEventListener("click", () => showSection(button.dataset.section));
});
document.querySelectorAll(".tab").forEach((tab) => tab.addEventListener("click", () => switchTab(tab.dataset.tab)));

function isCollapsed() {
  return document.body.classList.contains("collapsed");
}

function setCollapsed(collapsed) {
  document.body.classList.toggle("collapsed", collapsed);
  $("sidebar").classList.toggle("collapsed", collapsed);
  const toggle = $("rail-toggle");
  const text = collapsed ? "Déplier la barre latérale" : "Replier la barre latérale";
  toggle.title = document.documentElement.lang === 'en' ? (collapsed ? "Expand the sidebar" : "Collapse the sidebar") : text;
  toggle.setAttribute("aria-label", toggle.title);
  toggle.setAttribute("aria-expanded", String(!collapsed));
  const brand = $("brand-toggle");
  brand.title = toggle.title;
  brand.setAttribute("aria-label", toggle.title);
  brand.setAttribute("aria-expanded", String(!collapsed));
}

function toggleSidebar() {
  autoCollapsed = false;
  setCollapsed(!isCollapsed());
  localStorage.setItem("mzz-sidebar-collapsed", String(isCollapsed()));
}
$("rail-toggle").addEventListener("click", toggleSidebar);
$("brand-toggle").addEventListener("click", toggleSidebar);

function syncSidebar() {
  const narrow = window.innerWidth < 1080;
  if (narrow && !isCollapsed()) { autoCollapsed = true; setCollapsed(true); }
  else if (!narrow && autoCollapsed) { autoCollapsed = false; setCollapsed(false); }
}
window.addEventListener("resize", syncSidebar);

$("fix-game").addEventListener("click", () => { locateGame(); });
$("fix-runtime").addEventListener("click", () => showSection("runtimes"));
$("fix-shaders").addEventListener("click", () => {
  showSection("runtimes", { anchor: $("graphics-section") });
});
$("home-saves").addEventListener("click", () => showSection("saves"));
$("home-achievements-link").addEventListener("click", () => showSection("achievements"));
$("view-runtimes").addEventListener("click", async event => {
  const button = event.target.closest("button.community-source");
  if (!button) return;
  try { await invoke("open_community_source", { project: button.dataset.project }); }
  catch (error) { toast(launcherError(error)); }
});

document.querySelectorAll(".seg button").forEach((button) => {
  button.addEventListener("click", () => {
    const seg = button.closest(".seg");
    seg.querySelectorAll("button").forEach((b) => b.classList.toggle("on", b === button));
    markDirty();
  });
});

document.querySelectorAll("input, select").forEach((el) => {
  el.addEventListener("change", () => {
    if (!el.closest("#view-settings")) return;
    if (el.matches("#language-select, #monitor-select, #profile, #graphics-edit-profile")
      || el.closest("#graphics-editor-form")) return;
    const key = [...selectFields, ...checkFields].find(field => idFor(field) === el.id);
    if (key) editedSettings.add(key);
    markDirty();
  });
});

$("browse-game").addEventListener("click", async () => {
  try {
    const folder = await invoke("pick_game_folder");
    if (!folder) return;
    $("game-dir").value = folder;
    state.game = await invoke("detect_game_cmd", { path: folder });
    updateHome();
    markDirty();
  } catch (error) { setHint("game-status", error.message, false); }
});
$("verify-game").addEventListener("click", () => runVerificationAll());
$("verify-runtime").addEventListener("click", () => runVerificationAll());

async function copyText(text) {
  if (!text || text === "—") return;
  try {
    await navigator.clipboard.writeText(text);
    toast(t('common.copied'));
  } catch {
    try {
      const area = document.createElement("textarea");
      area.value = text;
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      document.execCommand("copy");
      area.remove();
      toast(t('common.copied'));
    } catch { toast(t('common.copyFailed')); }
  }
}
$("copy-game").addEventListener("click", () => copyText($("game-exe").textContent));
$("copy-runtime").addEventListener("click", () => copyText($("runtime-sha").textContent));
$("copy-command").addEventListener("click", () => copyText($("launch-command").textContent));

$("save").addEventListener("click", async () => { try { await saveSettings(); } catch (error) { toast(error.message); } });
$("cancel").addEventListener("click", async () => { await refreshAll(); clearDirty(); });

$("art-cover-pick").addEventListener("click", async () => {
  try { await invoke("artwork_pick", { kind: "cover" }); await applyArtwork(true); toast("Jaquette locale appliquée."); }
  catch (error) { toast(String(error?.message ?? error)); }
});
$("art-cover-reset").addEventListener("click", async () => {
  try { await invoke("artwork_reset", { kind: "cover" }); await applyArtwork(true); toast("Jaquette MzzLabs rétablie."); }
  catch (error) { toast(String(error?.message ?? error)); }
});
$("art-bg-pick").addEventListener("click", async () => {
  try { await invoke("artwork_pick", { kind: "background" }); await applyArtwork(true); toast("Fond local appliqué."); }
  catch (error) { toast(String(error?.message ?? error)); }
});
$("art-bg-reset").addEventListener("click", async () => {
  try { await invoke("artwork_reset", { kind: "background" }); await applyArtwork(true); toast("Fond MzzLabs rétabli."); }
  catch (error) { toast(String(error?.message ?? error)); }
});
$("open-cache").addEventListener("click", () => invoke("open_cache").catch((e) => setHint("cache-status", e.message, false)));
async function adoptCacheBook(path) {
  const candidate = cacheCandidates.find(item => item.path === path);
  if (!candidate) { toast("Recettes compatibles introuvables."); return; }
  const size = Number(candidate.book_bytes || 0) > 0
    ? `${(Number(candidate.book_bytes) / 1048576).toFixed(0)} Mo`
    : "les fichiers de recettes";
  const ok = await confirmAction("Récupérer les recettes historiques", `<p>${size} de recettes compatibles avec <b>${escapeHtml(candidate.cache_sha.slice(0, 12))}…</b> seront fusionnés dans le cache actif.</p><p class="modal-note">Fusion transactionnelle : les shaders traduits et la bibliothèque hôte actuelle ne sont pas remplacés. Les anciens fichiers de recettes sont sauvegardés. La source reste intacte.</p>`, "Fusionner les recettes", false);
  if (!ok) return;
  busy = true;
  updateHome();
  try {
    await invoke("adopt_cache", { source: candidate.path, bookOnly: true });
    await refreshCache();
    await refreshPreparation();
    await refreshAll();
    toast("Recettes fusionnées. Lance une préparation complète pour fabriquer les PSO.");
  } catch (error) {
    toast(`Recettes : ${error?.message ?? error}`);
  } finally {
    busy = false;
    updateHome();
  }
}

$("home-adopt-book").addEventListener("click", () => adoptCacheBook($("home-adopt-book").dataset.path));
$("adopt-cache").addEventListener("click", () => {
  const candidate = cacheCandidates.find(item => item.compatible && !item.active && !cache?.book_merged);
  if (candidate) adoptCacheBook(candidate.path);
});
$("clear-cache").addEventListener("click", async () => {
  const ok = await confirmAction("Vider le cache portable", "<p>Le cache actif sera archivé dans le dossier portable. Vous pourrez le restaurer ensuite.</p>", "Archiver et vider", true);
  if (!ok) return;
  try {
    const archive = await invoke("clear_portable_cache");
    await refreshCache();
    await refreshPreparation();
    toast(archive ? "Cache vidé et archivé." : "Le cache est déjà vide.");
  } catch (error) { setHint("cache-status", String(error?.message ?? error), false); }
});
$("backup-cache").addEventListener("click", async () => {
  try { await invoke("backup_cache"); await refreshCache(); updateHome(); toast("Cache shaders sauvegardé."); }
  catch (error) { setHint("cache-status", error.message, false); }
});
$("restore-cache").addEventListener("click", async () => {
  const ok = await confirmAction("Restaurer le cache", "<p>Restaurer la dernière sauvegarde du cache shaders ?</p><p>Le cache actuel sera remplacé.</p>", "Restaurer", true);
  if (!ok) return;
  try { await invoke("restore_cache"); await refreshCache(); await refreshPreparation(); toast("Cache shaders restauré."); }
  catch (error) { setHint("cache-status", error.message, false); }
});

$("open-saves").addEventListener("click", () => invoke("open_saves").catch((e) => setHint("saves-status", e.message, false)));
$("open-logs").addEventListener("click", () => invoke("open_logs").catch((e) => setHint("saves-status", e.message, false)));
$("open-config").addEventListener("click", () => invoke("open_config").catch((e) => setHint("config-path", e.message, false)));
$("backup-saves")?.addEventListener("click", async () => {
  try { await invoke("backup_saves"); await refreshSavesPage(); updateHome(); toast(t("saves.backupDone")); }
  catch (error) { toast(launcherError(error)); }
});
async function restoreSaveBackup(requested) {
  try {
    const backups = await invoke("list_save_backups");
    const backup = backups.find(item => item.restorable && (!requested || item.name === requested));
    if (!backup) { toast(t("saves.noRestore")); return; }
    const legacy = backup.profile === null;
    const ok = await confirmAction(t("saves.restoreTitle"),
      `<p>${escapeHtml(backup.name)}</p><p>${escapeHtml(t("saves.restoreCopy"))}</p>${legacy ? `<p>${escapeHtml(t("saves.restoreLegacy"))}</p>` : ""}`,
      t("saves.restoreTitle"), true);
    if (!ok) return;
    await invoke("restore_saves", { backup: backup.name, confirmLegacy: legacy });
    await refreshSavesPage();
    updateHome();
    toast(t("saves.restoreDone"));
  } catch (error) { toast(launcherError(error)); }
}
$("restore-saves")?.addEventListener("click", () => restoreSaveBackup());
$("export-saves").addEventListener("click", async () => {
  try { const p = await invoke("export_saves"); setHint("saves-status", `Exporté vers ${p}`, true); toast("Sauvegardes exportées."); }
  catch (error) { setHint("saves-status", error.message, false); }
});
$("import-saves").addEventListener("click", async () => {
  try { const p = await invoke("import_saves"); await refreshSaves(); updateHome(); setHint("saves-status", `Copie importée dans ${p}`, true); toast("Sauvegardes importées."); }
  catch (error) { setHint("saves-status", error.message, false); }
});

$("report").addEventListener("click", async () => {
  try { const p = await invoke("diagnostic_report", { settings: collectSettings() }); setHint("config-path", `Rapport : ${p}`, true); toast("Rapport créé."); }
  catch (error) { setHint("config-path", error.message, false); }
});
$("recheck").addEventListener("click", async () => {
  try { await refreshAll(); toast(state.runtime.valid ? "Runtime revérifié." : state.runtime.message); }
  catch (error) { setHint("runtime-status", error.message, false); }
});

/* ---------- Launch ---------- */

async function launchGame(background = false) {
  if (busy || isGameActive()) return;
  if (preload?.state === "running") { toast(t("close.preloadActive")); return; }
  if (!state?.settings?.onboarding_done) { openWizard(); return; }
  busy = true;
  updateHome();
  try {
    await saveSettings(false);
    const result = await invoke("launch_game");
    launchGraceUntil = Date.now() + 20000;
    await refreshSaves();
    updateHome();
    if (result.migrated_save) toast("Sauvegarde VIctory existante importée dans Mzz. Runtime lancé.");
    else if (!background) toast(`Runtime lancé (PID ${result.pid}).`);
    if (result.f1_imported?.length) toast(`${result.f1_imported.length} valeur(s) F1 importée(s) dans le profil actif.`);
    if (result.f1_conflicts?.length) toast(`Conflit F1 : ${result.f1_conflicts.join(", ")}. La valeur F1 a été appliquée.`);
    if (result.runtime_changed) toast("Runtime modifié : surcharges F1 archivées, profil rechargé.");
    toast("Jeu lancé. Le launcher reste ouvert pendant la session.");
    if (background && appWindow) await appWindow.hide();
  } catch (error) {
    const message = typeof error === "string" ? error : error?.message ?? "inconnue";
    toast(`Erreur : ${message}`);
    if (appWindow) { try { await appWindow.show(); await appWindow.setFocus(); } catch {} }
  } finally {
    busy = false;
    updateHome();
  }
}

$("play").addEventListener("click", async () => {
  const phase = launcherPhase();
  if (phase === "no_game") { await locateGame(); return; }
  if (phase === "runtime_missing") { await installRuntimeFromHome(); return; }
  if (phase === "cache_missing") {
    const choice = await openModal({
      title: "Préparation graphique incomplète",
      html: "<p>Le cache graphique n'est pas encore préparé. Tu peux préparer les shaders et pipelines maintenant, ou lancer le jeu immédiatement : le moteur compilera à la demande.</p><p class=\"modal-note\">La préparation peut continuer sans bloquer cette fenêtre.</p>",
      okLabel: "Préparer et jouer",
      cancelLabel: "Jouer maintenant",
    });
    if (choice === true) { openPreload(); return; }
    launchGame(false); return;
  }
  if (phase === "preparing" || phase === "error") { openPreload(); return; }
  if (["ready", "ready_partial", "runtime_managed"].includes(phase)) { launchGame(false); return; }
  await locateGame();
});

let lastUpdate = null;
let updateLastChecked = null;
let updateCheckStarted = false;
let startupUpdate;
let launcherInstallRunning = false;
let runtimeFeed = [];
let windowSizeTimer = null;
let windowPositionTimer = null;

function setUpdateBell(available, latest = "") {
  const bell = $("update-bell");
  if (!bell) return;
  const downloading = false;
  bell.hidden = !available;
  bell.classList.toggle("available", available);
  bell.classList.toggle("downloading", downloading);
  bell.title = downloading ? "Téléchargement en cours" : (available ? `Mise à jour ${latest} disponible` : "Mises à jour");
  bell.setAttribute("aria-label", bell.title);
}

function renderUpdatePopover() {
  if (!state) return;
  const current = state.public_version || state.version || "";
  const technical = state.version && state.version !== state.public_version ? ` · paquet ${state.version}` : "";
  $("update-popover-version").textContent = `VI Mzz Launcher ${current}${technical}`;
  let status = "Mises à jour non vérifiées.";
  if (lastUpdate?.error) status = `Erreur : ${lastUpdate.error}`;
  else if (lastUpdate?.unpublished) status = "Aucun canal stable publié sur GitHub.";
  else if (lastUpdate?.available) status = `Mise à jour ${lastUpdate.latest} disponible.`;
  else if (lastUpdate) status = `À jour (${lastUpdate.current || current}).`;
  $("update-popover-status").textContent = status;
  $("update-popover-check").textContent = updateLastChecked
    ? `Dernière vérification : ${updateLastChecked.toLocaleTimeString(locale())}`
    : "Aucune vérification effectuée.";
  $("update-popover-view").hidden = !lastUpdate?.available;
}

function toggleUpdatePopover(force) {
  const panel = $("update-popover");
  if (!panel) return;
  const show = force ?? panel.hidden;
  panel.hidden = !show;
  if (show) renderUpdatePopover();
}

async function checkForUpdates({ silent = false } = {}) {
  const url = $("update-url")?.value.trim();
  if (!url) return;
  if (!silent) $("update-result").textContent = "Vérification…";
  try {
    const result = await invoke("update_check", { url });
    lastUpdate = result;
    updateLastChecked = new Date();
    renderUpdatePopover();
    if (result.error) {
      if (!silent) $("update-result").textContent = `Erreur : ${result.error}`;
      $("open-release").hidden = true;
      $("download-update").hidden = true;
      setUpdateBell(false);
      return;
    }
    setUpdateBell(result.available, result.latest);
    $("download-update").hidden = !result.available || !result.launcher_url;
    $("open-release").hidden = !result.available || Boolean(result.launcher_url);
    $("update-result").textContent = result.unpublished ? "Aucune mise à jour publiée sur le canal stable." : result.available
      ? `Mise à jour disponible : ${result.latest} (installé ${result.current}). ${result.notes}`
      : `À jour (${result.current}). Canal ${result.channel}.`;
    if (result.available && !silent) showLauncherUpdate();
    if (result.available && !silent) toast(`Mise à jour ${result.latest} disponible.`);
    return result;
  } catch (error) {
    if (!silent) $("update-result").textContent = String(error?.message ?? error);
    updateLastChecked = new Date();
    setUpdateBell(false);
    renderUpdatePopover();
  }
}

function migrateStoredWindowSize() {
  const oldKey = "mzz-window-size";
  const newKey = "mzz-window-size-v2";
  if (localStorage.getItem(newKey)) return;
  try {
    const raw = localStorage.getItem(oldKey);
    if (!raw) return;
    const size = JSON.parse(raw);
    // 1296x774 was the old default. Drop only that exact value so a genuine
    // personal resize survives the 1200x720 migration.
    if (size?.width === 1296 && size?.height === 774) {
      localStorage.removeItem(oldKey);
      return;
    }
    if (size?.width >= 1024 && size?.height >= 640) localStorage.setItem(newKey, raw);
  } catch { /* ignore malformed legacy state */ }
}

document.addEventListener("contextmenu", event => {
  if (!event.target.closest('input:not([type="checkbox"]):not([type="radio"]), textarea, [contenteditable="true"]')) event.preventDefault();
});
document.addEventListener("dragstart", event => {
  if (event.target.closest("img")) event.preventDefault();
});

async function restoreWindowSize() {
  if (!appWindow) return;
  migrateStoredWindowSize();
  try {
    const raw = localStorage.getItem("mzz-window-size-v2");
    const size = raw ? JSON.parse(raw) : null;
    if (size?.width >= 1024 && size?.height >= 640) {
      // Update the previous default once. Explicitly resized windows keep their size.
      const wasDefault = (size.width === 1200 && size.height === 701) || (size.width === 1250 && size.height === 735);
      const dimensions = wasDefault ? { width: 1320, height: 780 } : size;
      await appWindow.setSize(new window.__TAURI__.window.LogicalSize(dimensions.width, dimensions.height));
      if (wasDefault) localStorage.setItem("mzz-window-size-v2", JSON.stringify(dimensions));
    }
  } catch { /* la taille par défaut reste valable */ }
  let placed = false;
  try {
    const raw = localStorage.getItem("mzz-window-position-v1");
    const position = raw ? JSON.parse(raw) : null;
    if (Number.isFinite(position?.x) && Number.isFinite(position?.y)) {
      await invoke("move_window", { x: Math.round(position.x), y: Math.round(position.y) });
      placed = true;
    }
  } catch { /* le centrage reste le repli sûr */ }
  if (!placed) {
    try { await appWindow.center(); } catch {}
  }
  // The stored position may come from another DPI/monitor or a removed display.
  // The backend clamps the real window rect to the monitor work area so it
  // cannot open off-screen; a stale position falls back to the nearest monitor.
  try { await invoke("fit_window"); } catch {}
}

function rememberWindowSize() {
  clearTimeout(windowSizeTimer);
  windowSizeTimer = setTimeout(async () => {
    if (!appWindow) return;
    try {
      const physical = await appWindow.innerSize();
      const scale = await appWindow.scaleFactor();
      const logical = physical.toLogical(scale);
      localStorage.setItem("mzz-window-size-v2", JSON.stringify({ width: Math.round(logical.width), height: Math.round(logical.height) }));
    } catch {}
  }, 500);
}

function rememberWindowPosition() {
  clearTimeout(windowPositionTimer);
  windowPositionTimer = setTimeout(async () => {
    if (!appWindow) return;
    try {
      const origin = await appWindow.outerPosition();
      localStorage.setItem("mzz-window-position-v1", JSON.stringify({ x: Math.round(origin.x), y: Math.round(origin.y) }));
    } catch {}
  }, 500);
}
window.addEventListener("resize", rememberWindowSize);
try { appWindow?.onMoved?.(() => rememberWindowPosition()); } catch {}

$("update-url")?.addEventListener("input", (event) => { event.target.dataset.userEdited = "1"; });
$("check-update")?.addEventListener("click", () => checkForUpdates({ silent: false }));
$("update-bell")?.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleUpdatePopover();
  if (!$("update-popover").hidden) checkForUpdates({ silent: false });
});
$("update-popover-close")?.addEventListener("click", () => toggleUpdatePopover(false));
$("update-popover-check-btn")?.addEventListener("click", () => checkForUpdates({ silent: false }));
$("update-popover-view")?.addEventListener("click", () => {
  toggleUpdatePopover(false);
  showLauncherUpdate();
});
document.addEventListener("click", (event) => {
  const panel = $("update-popover");
  if (panel && !panel.hidden && !panel.contains(event.target) && !$("update-bell")?.contains(event.target)) {
    toggleUpdatePopover(false);
  }
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") toggleUpdatePopover(false);
});
$("update-bell")?.addEventListener("mouseenter", () => { if (lastUpdate?.latest) $("update-bell").title = `Mise à jour ${lastUpdate.latest} disponible`; });

$("open-release")?.addEventListener("click", async () => {
  try { await invoke("open_launcher_release"); }
  catch (error) { toast(String(error)); }
});

$("download-update")?.addEventListener("click", showLauncherUpdate);

function showLauncherUpdate() {
  const update = lastUpdate;
  if (!update?.available || !update.launcher_url || !update.launcher_signature) return;
  const dialog = $("launcher-update-dialog");
  if (dialog.open) return;
  $("launcher-update-version").textContent = `${update.current} → ${update.latest}`;
  $("launcher-update-notes").textContent = update.notes || "";
  $("launcher-update-notes").hidden = !update.notes;
  $("launcher-update-progress").hidden = true;
  $("launcher-update-feedback").textContent = "";
  $("launcher-update-install").onclick = () => installLauncherUpdate(update);
  dialog.showModal();
}

$("launcher-update-later").onclick = () => $("launcher-update-dialog").close();
$("launcher-update-dialog").addEventListener("cancel", event => {
  if (launcherInstallRunning) event.preventDefault();
});

async function installLauncherUpdate(update) {
  if (launcherInstallRunning) return;
  const action = $("launcher-update-install");
  const later = $("launcher-update-later");
  const progress = $("launcher-update-progress");
  const feedback = $("launcher-update-feedback");
  launcherInstallRunning = action.disabled = later.disabled = true;
  progress.hidden = false;
  progress.removeAttribute("value");
  feedback.textContent = "Téléchargement…";
  try {
    await downloadLauncherUpdate(update, ({ percent, message }) => {
      if (percent != null) progress.value = percent;
      feedback.textContent = message;
    });
  } catch (error) {
    feedback.textContent = launcherError(error);
  } finally {
    launcherInstallRunning = action.disabled = later.disabled = false;
  }
}

// The startup screen and the settings dialog use the same verified installer.
async function downloadLauncherUpdate(update, report) {
  let status = await invoke("download_start", {
    url: update.launcher_url,
    filename: `VI-Mzz-Launcher-${update.launcher_sha256.slice(0, 16)}.exe`,
    expectedSha256: update.launcher_sha256, kind: "update"
  });
  while (status.state === "running") {
    await report({
      percent: status.total ? Math.min(100, 100 * status.current / status.total) : null,
      message: "Téléchargement…"
    });
    await new Promise(resolve => setTimeout(resolve, 350));
    status = await invoke("download_status");
  }
  if (status.state !== "done") throw new Error(status.error || status.message || "Téléchargement interrompu.");
  await report({ percent: 100, message: "Vérification de la signature et ouverture de l’installateur…" });
  await invoke("update_apply_launcher", {
    installer: status.destination, sha256: update.launcher_sha256, signature: update.launcher_signature
  });
}

async function refreshRuntimeFeed() {
  const status = $("runtime-feed-status");
  const select = $("runtime-feed-version");
  const install = $("install-runtime-update");
  try {
    runtimeFeed = await invoke("mzz_runtime_catalog");
    select.replaceChildren(...runtimeFeed.map((release, index) => new Option(release.version, index)));
    select.hidden = install.hidden = runtimeFeed.length === 0;
    status.textContent = runtimeFeed.length ? "Versions publiées · Installation à la demande" : "Aucune version publiée dans le catalogue.";
  } catch (error) {
    status.textContent = launcherError(error);
  }
}
$("refresh-runtime-feed").onclick = refreshRuntimeFeed;
$("install-runtime-update").onclick = async () => {
  const release = runtimeFeed[Number($("runtime-feed-version").value)];
  if (!release || busy) return;
  const button = $("install-runtime-update");
  button.disabled = true;
  $("runtime-feed-status").textContent = `Installation de ${release.version}…`;
  try {
    const record = await invoke("runtime_install_url", {
      url: release.url, sha256: release.sha256, signature: release.signature
    });
    await refreshRuntimes();
    $("runtime-feed-status").textContent = `${record.version} installé · Sélectionne « Utiliser cette version » pour le lancer.`;
  } catch (error) {
    $("runtime-feed-status").textContent = launcherError(error);
  } finally {
    button.disabled = false;
  }
};

$("stop-game").addEventListener("click", async () => {
  if (busy) return;
  const ok = await confirmAction("Arrêter le jeu", "<p>Le jeu va recevoir une demande de fermeture normale.</p><p class=\"modal-note\">Sauvegarde ta progression dans le jeu si possible. Si le jeu ne répond pas, tu pourras forcer l’arrêt.</p>", "Arrêter", true);
  if (!ok) return;
  $("stop-game").disabled = true;
  closing = true;
  try {
    let result = await invoke("stop_game", { force: false });
    if (!result.closed) {
      const force = await confirmAction("Le jeu ne répond pas", "<p>La fermeture normale n’a pas abouti.</p><p><strong>Forcer l’arrêt peut faire perdre la progression non sauvegardée.</strong></p>", "Forcer l’arrêt", true);
      if (!force) { $("stop-game").disabled = false; return; }
      result = await invoke("stop_game", { force: true });
    }
    if (result.closed) {
      gameRunning = false;
      launchGraceUntil = 0;
      void refreshLatestUltimate();
      toast("Jeu arrêté.");
      await pollGameStatus();
    } else {
      toast("Le jeu est toujours en cours.");
    }
  } catch (error) { toast(error.message); }
  finally { $("stop-game").disabled = false; closing = false; updateHome(); }
});

/* ---------- Menu trois points ---------- */

function closeMoreMenu() {
  $("more-menu").hidden = true;
  $("more-menu").classList.remove("opens-up");
  $("play-more").setAttribute("aria-expanded", "false");
}

function toggleMoreMenu(event) {
  event.preventDefault();
  event.stopPropagation();
  const open = $("more-menu").hidden;
  $("more-menu").hidden = !open;
  if (open) {
    const menu = $("more-menu");
    const trigger = $("play-more").getBoundingClientRect();
    const viewport = $("view-home").getBoundingClientRect();
    const bottom = Math.min(window.innerHeight, viewport.bottom);
    menu.classList.toggle("opens-up", trigger.bottom + menu.offsetHeight + 8 > bottom);
  }
  $("play-more").setAttribute("aria-expanded", String(open));
  if (open) $("more-menu").querySelector("button")?.focus({ preventScroll: true });
}

$("play-more").addEventListener("click", toggleMoreMenu);
$("more-menu").addEventListener("click", (event) => event.stopPropagation());
document.addEventListener("click", closeMoreMenu);
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !$("more-menu").hidden) {
    closeMoreMenu();
    $("play-more").focus();
  }
});

$("create-shortcut").addEventListener("click", async () => {
  closeMoreMenu();
  try {
    const result = await invoke("create_desktop_shortcut");
    state.settings.shortcut_path = result.path;
    toast("Raccourcis créés sur le bureau : « Grand Theft Auto VI » et « VI Mzz Launcher ».");
  } catch (error) { toast(`Raccourci : ${error.message}`); }
});
$("open-saves-menu").addEventListener("click", () => {
  closeMoreMenu();
  invoke("open_saves").catch((error) => toast(error.message));
});

/* ---------- Assistant première configuration ---------- */

let wizardStep = 1;
let legacyProfiles = [];
let selectedLegacy = null;

function setWizardStep(step) {
  wizardStep = Math.min(4, Math.max(1, step));
  document.querySelectorAll(".wstep").forEach((section) => section.classList.toggle("active", Number(section.dataset.wstep) === wizardStep));
  document.querySelectorAll("#w-progress span").forEach((span) => span.classList.toggle("on", Number(span.dataset.wp) === wizardStep));
  $("w-back").disabled = wizardStep === 1;
  $("w-next").textContent = wizardStep === 4 ? "Terminer" : t('common.continue');
}

function renderLegacyProfiles() {
  const container = $("w-saves");
  if (!legacyProfiles.length) {
    container.innerHTML = '<p class="modal-note">Aucune sauvegarde VIctory détectée. Le jeu démarrera sur une nouvelle partie.</p>';
    selectedLegacy = null;
    return;
  }
  container.innerHTML = legacyProfiles.map((entry) => `
    <label class="save-choice">
      <input type="radio" name="legacy" value="${escapeHtml(entry.profile)}" ${selectedLegacy === entry.profile ? "checked" : ""}>
      <span><strong>${escapeHtml(entry.profile)}</strong>
        <small>${entry.files} fichiers · ${(entry.bytes / 1048576).toFixed(1)} Mo · ${new Date(entry.modified * 1000).toLocaleDateString(locale())}</small>
      </span>
    </label>`).join("");
  container.querySelectorAll('input[name="legacy"]').forEach((input) => {
    input.addEventListener("change", () => { selectedLegacy = input.value; });
  });
}

async function loadLegacyProfiles() {
  $("w-saves").textContent = t('common.loading');
  try {
    legacyProfiles = await invoke("detect_legacy_saves");
    if (legacyProfiles.length && !selectedLegacy) selectedLegacy = legacyProfiles[0].profile;
    renderLegacyProfiles();
  } catch (error) { $("w-saves").textContent = error.message; }
}

function updateWizardRuntimeUi() {
  const valid = Boolean(state?.runtime?.valid);
  const path = state?.settings?.runtime_path || "";
  $("w-runtime-path").value = path;
  $("w-runtime-status").textContent = valid
    ? `Runtime actif : ${state.runtime.message}`
    : (path ? (state?.runtime?.message || "Runtime invalide.") : "Aucun runtime installé. Installe Mzz Engine ou adopte un runtime détecté.");
  $("w-runtime-status").style.color = valid ? "var(--ok)" : "var(--bad)";
  const install = $("w-install-runtime");
  install.textContent = valid ? "Réinstaller Mzz Engine" : "Installer Mzz Engine";
  const candidate = runtimeCandidates.find(item => item.compatible && item.path !== path);
  const found = $("w-runtime-found");
  if (found) {
    found.hidden = !candidate;
    if (candidate) {
      $("w-runtime-found-meta").textContent = `${candidate.version} · SHA ${candidate.sha256.slice(0, 12)}… · ${candidate.message}`;
      $("w-adopt-runtime").dataset.path = candidate.path;
    }
  }
}

async function openWizard() {
  $("w-game-dir").value = state?.settings?.game_dir || "";
  $("w-runtime-path").value = state?.settings?.runtime_path || "";
  $("w-game-status").textContent = state?.game?.message || "Non vérifié.";
  $("w-runtime-status").textContent = state?.runtime?.message || "Non vérifié.";
  $("onboarding").hidden = false;
  setWizardStep(1);
  loadLegacyProfiles();
  await Promise.all([loadDefaultRuntime(), discoverRuntimes()]);
  updateWizardRuntimeUi();
}

$("w-browse-game").addEventListener("click", async () => {
  try {
    const folder = await invoke("pick_game_folder");
    if (folder) $("w-game-dir").value = folder;
  } catch (error) { $("w-game-status").textContent = error.message; }
});
$("w-verify-game").addEventListener("click", verifyWizardGame);
async function verifyWizardGame() {
  try {
    const detection = await invoke("detect_game_cmd", { path: $("w-game-dir").value.trim() });
    state.game = detection;
    $("w-game-status").textContent = detection.message;
    $("w-game-status").style.color = detection.valid ? "var(--ok)" : "var(--bad)";
    return detection.valid;
  } catch (error) { $("w-game-status").textContent = error.message; return false; }
}
$("w-verify-runtime").addEventListener("click", verifyWizardRuntime);
$("w-install-runtime").addEventListener("click", () => startRuntimeInstall("wizard"));
$("w-runtime-cancel").addEventListener("click", async () => {
  try { await invoke("runtime_install_cancel"); } catch (error) { toast(String(error?.message ?? error)); }
});
$("w-adopt-runtime").addEventListener("click", async () => {
  if (await adoptRuntimeCandidate($("w-adopt-runtime").dataset.path)) {
    $("w-runtime-path").value = state?.settings?.runtime_path || "";
    updateWizardRuntimeUi();
    setWizardStep(3);
  }
});
$("w-browse-runtime").addEventListener("click", () => importRuntimeArchive("wizard"));
async function verifyWizardRuntime() {
  const path = $("w-runtime-path").value.trim() || state?.settings?.runtime_path || "";
  if (!path) {
    const candidate = runtimeCandidates.find(item => item.compatible);
    toast(candidate ? "Un runtime compatible est détecté : utilise « Adopter »." : "Aucun runtime actif. Installe Mzz Engine ou importe une archive.");
    $("w-runtime-status").textContent = "Aucun runtime actif.";
    $("w-runtime-status").style.color = "var(--bad)";
    return false;
  }
  try {
    const detection = await invoke("detect_runtime_cmd", { path });
    state.runtime = detection;
    if (detection.valid) {
      try {
        const caps = await invoke("runtime_capabilities", { settings: { ...collectSettings(), runtime_path: path } });
        if (caps.contract < 1) {
          detection.valid = false;
          detection.message = "Le manifeste ne déclare pas le contrat de préparation requis.";
        }
      } catch {
        detection.valid = false;
        detection.message = "Manifeste de runtime absent : provenance non vérifiée.";
      }
    }
    $("w-runtime-status").textContent = detection.message;
    $("w-runtime-status").style.color = detection.valid ? "var(--ok)" : "var(--bad)";
    return detection.valid;
  } catch (error) { $("w-runtime-status").textContent = error.message; return false; }
}
$("w-refresh-saves").addEventListener("click", loadLegacyProfiles);
$("w-back").addEventListener("click", () => setWizardStep(wizardStep - 1));

async function finishWizard() {
  const settings = collectSettings();
  settings.game_dir = $("w-game-dir").value.trim();
  settings.runtime_path = $("w-runtime-path").value.trim();
  if (!state.runtime?.valid || state.runtime.path !== settings.runtime_path || !state.runtime.sha256) {
    toast("Installe ou adopte Mzz Engine avant de terminer. Tu peux aussi choisir « Configurer plus tard » et l’installer depuis l’accueil.");
    $("w-runtime-status").textContent = "Runtime requis avant de terminer.";
    $("w-runtime-status").style.color = "var(--bad)";
    return;
  }
  settings.runtime_sha = state.runtime.sha256;
  settings.onboarding_done = true;
  settings.save_profile_id = selectedLegacy || "";
  if (selectedLegacy) {
    try { await invoke("import_legacy_save", { profile: selectedLegacy, settings }); }
    catch (error) {
      if (!String(error.message).includes("existe déjà")) { toast(error.message); return; }
    }
  }
  try {
    const saved = await invoke("save_settings", { settings, registerRuntime: true });
    state = saved;
    fillSettings(state.settings);
    if ($("w-shortcut").checked) {
      try {
        const shortcut = await invoke("create_desktop_shortcut");
        state.settings.shortcut_path = shortcut.path;
        await invoke("save_settings", { settings: collectSettings() });
      } catch (error) { toast(`Raccourci non créé : ${error.message}`); }
    }
    $("onboarding").hidden = true;
    await refreshAll();
    toast("Configuration terminée. Le launcher est prêt.");
  } catch (error) { toast(error.message); }
}

$("w-later").addEventListener("click", async () => {
  try {
    const settings = collectSettings();
    settings.game_dir = $("w-game-dir").value.trim();
    settings.runtime_path = $("w-runtime-path").value.trim();
    settings.onboarding_done = true;
    state = await invoke("complete_onboarding", { settings });
    fillSettings(state.settings);
    $("onboarding").hidden = true;
    await refreshAll();
    toast("Configuration reportée. Tu peux installer le runtime depuis l’accueil.");
  } catch (error) { toast(String(error?.message ?? error)); }
});

$("w-next").addEventListener("click", async () => {
  if (wizardStep === 1) { if (!(await verifyWizardGame())) return; }
  else if (wizardStep === 2) {
    if (!state?.runtime?.valid) {
      const info = defaultRuntime || await loadDefaultRuntime();
      if (info.available) { await startRuntimeInstall("wizard"); return; }
      await offerRuntimeImport(info.error);
      return;
    }
  }
  else if (wizardStep === 4) { await finishWizard(); return; }
  setWizardStep(wizardStep + 1);
});

/* ---------- Demandes tray ---------- */

async function pollTrayRequests() {
  if (document.visibilityState === "hidden" || !state || busy || closeDialogOpen || preload?.state === "running") return;
  try {
    const request = await invoke("take_launch_request");
    if (request.launch) {
      if (!state?.settings?.onboarding_done) openWizard();
      else if (!busy && !isGameActive()) await launchGame(Boolean(request.background));
    }
    if (await invoke("take_quit_request")) await askClose("quit");
  } catch { /* le tray ne doit pas bloquer l'interface */ }
}

async function pollGameStatus() {
  if (document.visibilityState === "hidden") return;
  try {
    const status = await invoke("game_status");
    showEdition(status.edition);
    runtimeFailure = status.error || "";
    if (state?.native_monitor_sync && !status.running
        && typeof status.monitor === "string" && status.monitor !== state.settings.monitor) {
      state.settings.monitor = status.monitor;
      await refreshMonitors();
    }
    if (gameRunning && !status.running) {
      launchGraceUntil = 0;
      await Promise.all([refreshCache(), refreshPreparation()]);
      void refreshLatestUltimate();
      toast(runtimeFailure || t("home.gameClosed"));
    }
    const changed = gameRunning !== Boolean(status.running);
    $("side-game-running").hidden = !status.running;
    gameRunning = Boolean(status.running);
    if (changed && document.body.dataset.section === "mods") void refreshMods();
    rendererPid = status.pid || null;
    renderRenderer();
    updateHome();
  } catch { /* la vérification d'état ne doit jamais bloquer l'interface */ }
}

/* ---------- Runtimes ---------- */

function activeRuntime() {
  const path = state?.settings?.runtime_path?.toLowerCase();
  return path ? runtimeEntries.find(entry => entry.path.toLowerCase() === path) : null;
}

async function refreshRuntimeUi(render = true) {
  if (!state || runtimeUiPending || (render && document.visibilityState === "hidden")) return;
  const snapshot = state;
  runtimeUiPending = true;
  try {
    const next = await invoke("runtime_ui_state");
    if (snapshot !== state || typeof next.path !== "string") return;
    const stamp = JSON.stringify(next.stamp);
    const binaryChanged = runtimeFileStamp !== undefined && runtimeFileStamp !== stamp;
    if (next.path !== state.settings.runtime_path || (render && binaryChanged)) {
      if (render && !dirty && !busy && !isGameActive()) {
        runtimeFileStamp = stamp;
        await refreshAll();
      }
      return;
    }
    runtimeFileStamp = stamp;
    detectedNvidiaRtx = next.nvidia_rtx;
    state.runtime_rt = next.rt;
    const changed = next.profile !== state.settings.profile ||
      JSON.stringify(next.profiles) !== JSON.stringify(state.profiles);
    state.settings.profile = next.profile;
    state.profiles = next.profiles;
    if (changed) populateProfiles(next.profiles);
    if (render) {
      renderRuntimeBadges("home");
      renderRuntimeBadges("rt");
      if (changed) {
        $("rt-profiles").textContent = profileLabel(next.profile);
        $("profile-sync-note").textContent = t("settings.activeProfile") + " · " + profileLabel(next.profile);
      }
    }
  } catch {
    // Preserve the most recent snapshot if this read fails.
  } finally {
    runtimeUiPending = false;
  }
}

function renderRuntimeBadges(scope) {
  const valid = Boolean(state?.runtime?.valid);
  const rt = state?.runtime_rt;
  $(scope + "-badges").hidden = !valid;
  $(scope + "-platform").hidden = !valid;
  $(scope + "-nvidia").hidden = !valid || !detectedNvidiaRtx;
  $(scope + "-nvidia").title = "Carte NVIDIA RTX détectée par Windows";
  const ray = $(scope + "-rt");
  ray.hidden = !valid || typeof rt !== "boolean";
  ray.querySelector("span").textContent = rt ? "RT ON" : "RT OFF";
  ray.classList.toggle("enabled", rt === true);
  ray.title = document.documentElement.lang === "en" ? "Ray tracing (profile or active renderer)" : "Ray tracing (profil ou moteur actif)";
}

function runtimeLabel(entry) {
  const version = runtimeVersion(entry);
  return version ? `${entry.name} ${version}` : entry.name;
}

function runtimeVersion(entry) {
  const version = entry?.version?.trim();
  if (!version) return "";
  const normalize = value => value.replace(/[\s_-]+/g, "").toLowerCase();
  const words = entry.name.trim().split(/\s+/);
  return words.some((_, i) => normalize(words.slice(i).join("")) === normalize(version)) ? "" : version;
}

function knownSha(entry) {
  if (state?.settings?.runtime_path === entry.path) return state.settings.runtime_sha;
  return entry.sha256 || "";
}

function paintRuntimeSelect() {
  const select = $("home-runtime");
  if (!select || !state) return;
  const current = state.settings.runtime_path;
  // A parked runtime keeps its files but is not offered for a launch.
  const parked = new Set((state.settings.disabled_runtimes || []).map(path => String(path).toLowerCase()));
  const options = runtimeEntries.filter(entry => entry.path === current || !parked.has(String(entry.path || "").toLowerCase()));
  if (current && !options.some(entry => entry.path === current)) {
    options.push({ id: "current", name: "Runtime enregistré", path: current, version: "", source: "recorded", sha256: state?.settings?.runtime_sha || "" });
  }
  if (!options.length) options.push({ id: "none", name: "Aucun runtime", path: "", version: "", source: "recorded", sha256: "" });
  select.replaceChildren(...options.map(entry => new Option(runtimeLabel(entry), entry.path)));
  if (current) select.value = current;
  if (!select.value && options.length) select.value = options[0].path;
}

async function refreshRuntimes(render = true) {
  try { runtimeEntries = await invoke("list_runtimes"); } catch { runtimeEntries = []; }
  paintRuntimeSelect();
  if (render && state) populateProfiles(state.profiles);
  if (render) {
    renderRuntimePage();
    updateHome();
  }
}

function renderRenderer() {
  const name = state?.settings.runtime_path?.split(/[\\/]/).pop();
  $("rt-renderer").textContent = name ? name + (rendererPid ? ` · PID ${rendererPid}` : "") : "—";
}

function renderRuntimePage() {
  if (!state || !$("rt-name")) return;
  const settings = state.settings;
  $("rt-install-default").hidden = Boolean(state.runtime.valid);
  $("rt-nvidia-profile").disabled = !state.runtime.valid;
  $("rt-nvidia-detach").disabled = !state.runtime.valid || isGameActive();
  const preload = $("rt-native-preload");
  preload.hidden = true;
  if (state.runtime.valid) {
    const current = state.runtime;
    invoke("runtime_capabilities", { settings: collectSettings() }).then(caps => {
      if (state.runtime === current) preload.hidden = !caps.native_preload;
    }).catch(() => {});
  }
  const current = activeRuntime();
  $("rt-name").textContent = current ? runtimeLabel(current) : (settings.runtime_path ? t("runtime.recorded") : t("runtime.none"));
  // The title already carries name, version and revision. The build line is
  // kept only when it says something else (an older package whose build id
  // is not the version), never as the same value in a second spelling.
  const plain = (value) => (value || "").replace(/[^0-9a-z]/gi, "").toLowerCase();
  const build = current?.build || "";
  const repeatsTitle = plain(build) === plain(current?.version);
  $("rt-meta").textContent = build && !repeatsTitle
    ? build
    : current?.version ? "" : t("runtime.versionUnknown");
  $("rt-meta").hidden = !$("rt-meta").textContent || !settings.runtime_path;
  $("rt-sha").textContent = state.runtime.sha256 || "—";
  $("rt-path").textContent = settings.runtime_path || "—";
  $("rt-path").title = settings.runtime_path || "";
  renderRenderer();
  $("rt-cache").textContent = usesRuntimeManagedCache() ? t("runtime.cacheManaged") :
    (settings.runtime_path ? preparationView(preload).cacheLabel : "—");
  $("rt-profiles").textContent = settings.profile ? profileLabel(settings.profile) : "—";
  renderRuntimeSave();
  const sha = state.runtime.sha256 || "";
  $("rt-technical").textContent = state.runtime.valid
    ? t('runtime.technicalOk')
    : (settings.runtime_path ? (state.runtime.message || t('runtime.verifyBad')) : "Aucun runtime installé.");
  $("rt-gameplay").textContent = sha === AB_SHA ? t('runtime.gameplayTested') : sha === CANDIDATE_SHA ? t('runtime.gameplayCandidate') : "Non déclaré";
  renderRuntimeBadges("rt");
  $("rt-rollback").hidden = current?.source !== "managed";
  $("rt-configure").hidden = !state.runtime.valid || usesRuntimeManagedCache();
  $("rt-vodka-setup").hidden = !state.runtime.valid || !/vodka|mzz vice|native-f10/i.test([current?.name, current?.version, current?.build].join(" "));
  const pill = $("rt-verify-pill");
  pill.className = "verify-pill" + (state.runtime.valid ? "" : " bad");
  pill.querySelector("span").textContent = state.runtime.valid ? t('page.runtimes.verified') : t('runtime.verifyBad');

  const list = $("rt-list");
  const parked = new Set((settings.disabled_runtimes || []).map(path => String(path).toLowerCase()));
  const installed = current || !state.runtime.valid ? runtimeEntries : [
    { name: t("runtime.recorded"), path: settings.runtime_path, source: "recorded" }, ...runtimeEntries
  ];
  const cards = installed.filter(entry => entry.path === settings.runtime_path || !parked.has(entry.path.toLowerCase())).map(entry => {
    const active = entry.path.toLowerCase() === settings.runtime_path.toLowerCase();
    const disabled = parked.has(String(entry.path || "").toLowerCase());
    const entrySha = knownSha(entry);
    const tested = entrySha === AB_SHA;
    const candidate = entrySha === CANDIDATE_SHA;
    const badges = [];
    if (tested) badges.push(`<span class="badge green">${escapeHtml(t('runtime.gameplayTested'))}</span>`);
    if (candidate) badges.push(`<span class="badge">${escapeHtml(t('runtime.gameplayCandidate'))}</span>`);
    const source = entry.source === "managed" ? t('runtime.managed') : entry.source === "candidates" ? t('runtime.candidate') : entry.source === "disabled" ? t("runtime.parked") : t('runtime.recorded');
    const action = active ? `<span class="verify-pill"><i></i><span>Utilisée pour jouer</span></span>`
      : entry.source === "managed" && entry.id
        ? `<button class="ghost small" data-managed="${escapeHtml(entry.id)}">Utiliser cette version</button>`
        : `<button class="ghost small" data-runtime="${escapeHtml(entry.path)}">Utiliser cette version</button>`;
    const managedHere = !active && entry.source === "managed" && entry.id && entry.path.toLowerCase().includes("\\runtimes\\");
    const retire = managedHere ? `<button class="ghost small" data-retire="${escapeHtml(entry.id)}">Archiver</button>
      <button class="ghost small" data-retire="${escapeHtml(entry.id)}" data-delete-runtime>Supprimer</button>` : "";
    return `<article class="runtime-card${disabled ? " parked" : ""}">
      <div class="runtime-card-head">
        <div><b>${escapeHtml(entry.name)}</b><small>${escapeHtml([runtimeVersion(entry), source].filter(Boolean).join(" · "))}</small></div>
        <span class="runtime-actions">${action}${retire}</span>
      </div>
      <div class="runtime-badges">${badges.join("")}</div>
    </article>`;
  });
  if (!cards.length) cards.push(`<p class="modal-note">${escapeHtml(t("runtime.noOther"))}</p>`);
  list.innerHTML = cards.join("");
  list.querySelectorAll("button[data-retire]").forEach(button => {
    button.disabled = isGameActive();
    button.onclick = async () => {
      const archive = !button.hasAttribute("data-delete-runtime");
      const action = archive ? "Archiver" : "Supprimer";
      if (!await confirmAction(action + " ce runtime ?", archive
        ? "<p>Le runtime entier sera déplacé dans Data.</p>"
        : "<p>Les fichiers de cette version seront supprimés définitivement.</p>", action, !archive)) return;
      button.disabled = true;
      try {
        await invoke("retire_runtime", { id: button.dataset.retire, archive });
        await refreshRuntimes();
      } catch (error) { toast(launcherError(error)); }
      finally { button.disabled = false; }
    };
  });
  list.querySelectorAll("button[data-runtime]").forEach(button => {
    button.addEventListener("click", () => chooseRuntime(button.dataset.runtime));
  });
  list.querySelectorAll("button[data-managed]").forEach(button => {
    button.addEventListener("click", async () => {
      try {
        state = await invoke("runtime_activate_managed", { id: button.dataset.managed });
        await refreshAll();
        toast("Runtime géré activé.");
      } catch (error) { toast(String(error?.message ?? error)); }
    });
  });
  const archived = installed.filter(entry => entry.path !== settings.runtime_path && parked.has(entry.path.toLowerCase()));
  $("rt-preserved").hidden = archived.length === 0;
  $("rt-preserved-list").replaceChildren(...archived.map(entry => {
    const item = document.createElement("li");
    item.textContent = [entry.name, runtimeVersion(entry), entry.path].filter(Boolean).join(" · ");
    return item;
  }));
}

async function chooseRuntime(path) {
  if (!state || !path) return;
  try {
    const detection = await invoke("detect_runtime_cmd", { path });
    if (!detection.valid) { toast(detection.message || t('runtime.verifyBad')); return; }
    const input = collectSettings();
    input.runtime_path = path;
    input.runtime_sha = detection.sha256 || "";
    let caps = null;
    try { caps = await invoke("runtime_capabilities", { settings: input }); } catch { caps = null; }
    if (!caps || caps.contract < 1) {
      const ok = await confirmAction("Runtime non vérifié", `<p class="mono">${escapeHtml(path)}</p><p>Ce runtime ne déclare pas de manifeste de contrat compatible. Le sélectionner reste possible mais sa provenance et ses capacités ne sont pas vérifiées.</p>`, "Sélectionner quand même", true);
      if (!ok) return;
    }
    await window.saveGraphicsEdits?.();
    state = await invoke("save_settings", { settings: input, registerRuntime: true, editedFields: [...editedSettings] });
    await Promise.all([refreshCache(), refreshSaves(), refreshPreparation()]);
    fillSettings(state.settings);
    await refreshRuntimes();
    clearDirty();
    updateHome();
    toast(state.settings_conflicts.length
      ? t("settings.f1Conflict", { fields: state.settings_conflicts.join(", ") })
      : t("runtime.selectionSaved"));
  } catch (error) { toast(String(error?.message ?? error)); paintRuntimeSelect(); }
}

$("rt-verify").addEventListener("click", async () => {
  if (!state) return;
  try {
    await refreshAll();
    const detection = state.runtime;
    toast(detection.valid ? `${t('runtime.verifyOk')} · SHA-256 ${detection.sha256?.slice(0, 12)}…` : (detection.message || t('runtime.verifyBad')));
    await refreshRuntimes();
  } catch (error) { toast(String(error?.message ?? error)); }
});
$("rt-rollback").addEventListener("click", async () => {
  const ok = await confirmAction("Revenir au runtime précédent", "<p>Le pointeur actif et la configuration seront restaurés sur la version précédente.</p><p class=\"modal-note\">Le runtime actuel reste conservé dans la bibliothèque. Aucun fichier du jeu n’est modifié.</p>", "Revenir", true);
  if (!ok) return;
  try {
    state = await invoke("runtime_rollback_managed");
    await refreshAll();
    toast("Runtime précédent restauré.");
  } catch (error) { toast(String(error?.message ?? error)); }
});
$("rt-copy-sha").addEventListener("click", () => copyText(state?.runtime?.sha256));
$("rt-copy-path").addEventListener("click", () => copyText(state?.settings?.runtime_path));
$("rt-configure").addEventListener("click", async () => {
  const sha = state?.settings?.runtime_sha;
  try {
    const options = await invoke("runtime_options");
    const inputHtml = options.map(option => {
      const id = escapeHtml(option.key);
      const label = escapeHtml(t(`runtime.option.${option.key}`, {}, option.key));
      const control = option.choices.length
        ? `<select id="${id}">${option.choices.map(value => `<option value="${escapeHtml(value)}"${value === option.value ? " selected" : ""}>${escapeHtml(value || t("runtime.default"))}</option>`).join("")}</select>`
        : `<input id="${id}" type="text" inputmode="numeric" placeholder="${escapeHtml(t("runtime.default"))}" value="${escapeHtml(option.value)}">`;
      return `<label class="field"><span>${label}</span>${control}</label>`;
    }).join("");
    const pending = openModal({ title: `${t("card.configure")} · ${runtimeLabelForSelection()}`,
      html: `<p>${escapeHtml(t(options.length ? "runtime.fixedKeys" : "runtime.noOptions"))}</p><div class="runtime-option-list">${inputHtml}</div>`,
      okLabel: options.length ? t("settings.save") : t("common.close"), cancelLabel: t("common.cancel") });
    const controls = options.map(({ key }) => [key, $(key)]);
    if (await pending && controls.length) {
      const changes = Object.fromEntries(controls.map(([key, control]) => [key, control.value.trim()]));
      await invoke("set_runtime_options", { sha, changes });
      toast(t("settings.saved"));
    }
  } catch (error) { toast(launcherError(error)); }
});
$("rt-vodka-setup").addEventListener("click", async () => {
  try {
    const setup = await invoke("vodka_setup");
    const states = { verified: "Installé et vérifié", missing: "Manquant", unverified: "Présent, empreinte non vérifiée" };
    const list = setup.components.map(({ name, state }) =>
      `<li><strong>${escapeHtml(name)}</strong> · ${escapeHtml(states[state] || state)}</li>`).join("");
    const stable = setup.native && (state?.settings?.profile || "stable") === "stable";
    const mode = setup.mfg_unlocker ? "mfg" : setup.dlss_int8 || "";
    const choices = [["", "Bibliothèques standard"], ["mfg", "MFG Unlocker (expérimental)"],
      ["m-int8", "DLSS INT8 M (expérimental)"], ["l-int8", "DLSS INT8 L (expérimental)"]];
    const tuning = stable ? `<label class="field"><span>Accélérateur au prochain lancement</span>
      <select id="vodka-accelerator">${choices.map(([value, name]) =>
        `<option value="${value}"${mode === value ? " selected" : ""}>${name}</option>`).join("")}</select></label>` : "";
    const result = openModal({ title: "Composants VODKA",
      html: "<p>F10 ouvre les réglages natifs de VODKA en jeu. Les composants présents peuvent rester désactivés dans F10.</p>"
        + `<ul>${list}</ul>` + tuning,
      okLabel: stable ? t("settings.save") : t("common.close"), cancelLabel: t("common.cancel") });
    const control = $("vodka-accelerator");
    if (await result && stable && control) {
      const value = control.value;
      await invoke("set_vodka_accelerators", { sha: setup.sha, mfgUnlocker: value === "mfg", dlssInt8: value === "mfg" ? "" : value });
      toast(t("settings.saved"));
    }
  } catch (error) { toast(launcherError(error)); }
});
$("rt-nvidia-detach").addEventListener("click", async () => {
  try {
    const current = await invoke("runtime_nvidia_profile");
    if (!current.profile || !current.registered_application) {
      toast("Aucune association NVIDIA spécifique.");
      return;
    }
    const label = escapeHtml(current.registered_application);
    const profile = escapeHtml(current.profile);
    if (!await confirmAction("Rétablir les réglages NVIDIA par défaut",
      `<p>Retirer <b>${label}</b> du profil <b>${profile}</b> ? Une sauvegarde DRS sera créée.</p>`,
      "Retirer l’association", true)) return;
    const updated = await invoke("runtime_detach_nvidia", {
      profile: current.profile, application: current.registered_application
    });
    toast(updated.profile ? `Association NVIDIA restante : ${updated.profile}` : "Réglages NVIDIA par défaut.");
  } catch (error) {
    toast(launcherError(error));
  }
});
$("rt-nvidia-profile").addEventListener("click", async () => {
  try {
    const association = await invoke("runtime_nvidia_profile");
    const hasProfile = Boolean(association.profile);
    const pending = openModal({
      title: "Profil NVIDIA commun",
      html: '<p><code>' + escapeHtml(association.executable) + '</code></p><p>Profil commun · ' +
        escapeHtml(association.common_profile || "Non défini") + '</p><p>Les moteurs vérifiés sans association le reprendront au lancement. Les autres profils sont conservés.</p><p>' +
        escapeHtml(hasProfile
          ? association.profile + (association.specific_path ? " · chemin enregistré" : " · association renvoyée par le pilote")
          : association.suggested_profile
            ? "Profil existant détecté : " + association.suggested_profile + " (" + (association.suggested_applications || []).join(", ") + ")"
            : "Aucune association ni profil existant trouvé pour ce chemin.") +
        '</p>' + (hasProfile ? "" :
          '<label class="field"><span>Profil NVIDIA existant (vide = détection automatique)</span><input id="rt-nvidia-target" type="text" value="" placeholder="Détection automatique"></label>'),
      okLabel: hasProfile ? "Utiliser ce profil commun" : "Associer",
      cancelLabel: t("common.cancel"),
    });
    const input = $("rt-nvidia-target");
    if (input && association.common_profile) input.value = association.common_profile;
    if (await pending && (hasProfile || input)) {
      const updated = await invoke("runtime_associate_nvidia", { profile: association.profile || input.value.trim() });
      toast(updated.profile ? "Profil NVIDIA associé · " + updated.profile : "Association non confirmée.");
    }
  } catch (error) {
    toast(launcherError(error));
  }
});
$("rt-native-preload").addEventListener("click", async () => {
  if (!await confirmAction("Précompiler les pipelines", "<p>Le runtime ouvrira le menu du jeu dans un dossier de données isolé et quittera après avoir écrit sa bibliothèque de pipelines.</p>", "Précompiler")) return;
  const button = $("rt-native-preload");
  button.disabled = true;
  toast("Précompilation native en cours.");
  try {
    await invoke("runtime_native_preload");
    toast("Précompilation terminée. Le journal est disponible dans les données du launcher.");
  } catch (error) {
    toast(launcherError(error));
  } finally {
    button.disabled = false;
  }
});
$("rt-import").addEventListener("click", () => importRuntimeArchive("page"));
$("rt-install-default").addEventListener("click", () => installRuntimeFromPage());
$("rt-install-cancel").addEventListener("click", async () => {
  try { await invoke("runtime_install_cancel"); } catch (error) { toast(String(error?.message ?? error)); }
});
$("home-runtime")?.addEventListener("change", event => chooseRuntime(event.target.value));

/* ---------- Sauvegardes ---------- */

async function refreshDataLibrary() {
  const slots = $("data-save-slots");
  const groups = [
    ["saves", "data-save-archives"],
    ["graphics", "data-cache-archives"],
    ["runtimes", "data-runtime-archives"],
  ];
  try {
    const data = await invoke("data_library");
    slots.replaceChildren();
    const reference = data.slots.find(slot => saveReference(slot) === trophiesSlot) || data.slots[0];
    if (trophiesSlot && saveReference(reference) !== trophiesSlot) trophiesSlot = "";
    for (const [index, slot] of data.slots.entries()) {
      const row = document.createElement("article");
      row.className = "runtime-card";
      row.innerHTML = `<div class="runtime-card-head"><div>
        <b>${escapeHtml(slot.title || slot.slot)}</b>
        <small>${escapeHtml(slot.slot)} · ${dateOf(slot.saved_unix)}${index === 0 ? " · Dernière utilisée" : ""}${slot === reference ? " · Référence Succès et Ultimate" : ""}</small>
        </div><div class="runtime-actions">
        <button type="button" class="ghost small">Ouvrir le dossier</button>
        <button type="button" class="ghost small">Consulter dans Ultimate</button>
        <button type="button" class="ghost small">Archiver</button>
        <button type="button" class="ghost small">Supprimer</button>
        </div></div>`;
      const [open, inspect, archive, remove] = row.querySelectorAll("button");
      open.onclick = async () => {
        try { await invoke("open_save_slot", { path: slot.path }); }
        catch (error) { toast(launcherError(error)); }
      };
      inspect.onclick = () => {
        trophiesSlot = saveReference(slot);
        showSection("ultimate");
      };
      archive.disabled = isGameActive();
      archive.onclick = async () => {
        archive.disabled = true;
        try {
          await invoke("archive_save_slot", { path: slot.path });
          await refreshDataLibrary();
          toast("Copie vérifiée ajoutée aux archives.");
        } catch (error) { toast(launcherError(error)); }
        finally { archive.disabled = false; }
      };
      remove.disabled = isGameActive();
      remove.onclick = async () => {
        if (!await confirmAction("Supprimer cette sauvegarde ?", `<p><b>${escapeHtml(slot.title || slot.slot)}</b> sera retirée du jeu après vérification des copies de récupération.</p>`, "Supprimer", true)) return;
        remove.disabled = true;
        try {
          await invoke("delete_save_slot", { path: slot.path });
          await refreshSavesPage();
          await refreshHomeProgress();
          toast("Sauvegarde retirée du jeu.");
        } catch (error) { toast(launcherError(error)); }
        finally { remove.disabled = false; }
      };
      slots.append(row);
    }
    if (!slots.childElementCount) slots.textContent = "Aucune sauvegarde de jeu lisible.";
    for (const [key, id] of groups) {
      const list = $(id);
      list.replaceChildren();
      for (const entry of data[key]) {
        const row = document.createElement("article");
        row.className = "runtime-card";
        row.innerHTML = `<div class="runtime-card-head"><div><b>${escapeHtml(entry.name)}</b>
          <small>${dateOf(entry.modified)}</small></div>
          <div class="runtime-actions"><button type="button" class="ghost small">Ouvrir</button>
          ${entry.can_restore ? '<button type="button" class="ghost small">Restaurer</button>' : ""}<button type="button" class="ghost small" data-delete-archive>Supprimer</button></div></div>`;
        const open = row.querySelector("button");
        const restore = entry.can_restore ? row.querySelectorAll("button")[1] : null;
        const remove = row.querySelector("[data-delete-archive]");
        remove.disabled = isGameActive();
        remove.onclick = async () => {
          if (!await confirmAction("Supprimer cette archive ?", "<p>Cette copie sera supprimée définitivement.</p>", "Supprimer", true)) return;
          remove.disabled = true;
          try {
            await invoke("delete_data_archive", { path: entry.path, kind: key });
            await refreshSavesPage();
            toast("Archive supprimée.");
          } catch (error) { toast(launcherError(error)); }
          finally { remove.disabled = false; }
        };
        open.onclick = async () => {
          try { await invoke("open_data_archive", { path: entry.path }); }
          catch (error) { toast(launcherError(error)); }
        };
        if (restore) {
          restore.disabled = isGameActive();
          restore.onclick = async () => {
            if (!await confirmAction("Restaurer cette archive ?", "<p>La restauration utilise son emplacement d’origine si celui-ci est libre.</p>", "Restaurer")) return;
            restore.disabled = true;
            try {
              await invoke("restore_data_archive", { path: entry.path, kind: key });
              await refreshSavesPage();
              toast("Archive restaurée.");
            } catch (error) { toast(launcherError(error)); }
            finally { restore.disabled = false; }
          };
        }
        list.append(row);
      }
      if (!list.childElementCount) list.textContent = "Aucune archive.";
    }
    return data.slots[0] || null;
  } catch (error) {
    slots.textContent = launcherError(error);
  }
}

async function refreshSavesPage() {
  if (!state) return;
  await Promise.all([refreshSaves(), refreshContainers()]);
  const latest = await refreshDataLibrary();
  $("sv-state").textContent = latest ? latest.title || latest.slot : "Aucune sauvegarde de jeu lisible";
  $("sv-path").textContent = latest?.path || "—";
  $("sv-files").textContent = latest?.slot || "—";
  $("sv-modified").textContent = latest ? dateOf(latest.saved_unix) : "—";
  $("sv-size").textContent = latest?.size ? mb(latest.size) : "—";
  $("sv-progress").textContent = latest
    ? new Intl.NumberFormat(document.documentElement.lang, { style: "percent", maximumFractionDigits: 1 }).format(latest.completion / 100)
    : t('saves.progressUnavailable');
  $("sv-containers").innerHTML = containers.length
    ? containers.map(c => `<span class="container-chip"><b>${escapeHtml(c.kind)}</b> · v${escapeHtml(c.version)} · ${num(c.files)} fichiers · ${mb(c.bytes)}</span>`).join("")
    : `<span class="container-chip">${escapeHtml(t('saves.progressUnavailable'))}</span>`;

  const list = $("sv-legacy");
  let legacy = [];
  try { legacy = await invoke("detect_legacy_saves"); } catch { legacy = []; }
  if (!legacy.length) {
    list.innerHTML = `<p class="modal-note">Aucune sauvegarde VIctory détectée sur ce PC.</p>`;
    return;
  }
  list.innerHTML = legacy.map(profile => `<div class="rt-row">
    <div class="rt-copy"><b>${escapeHtml(profile.profile || "Sauvegarde VIctory")}</b><small>${num(profile.files)} fichiers · ${dateOf(profile.modified)}</small></div>
    <button class="ghost small" data-legacy="${escapeHtml(profile.profile)}">Importer</button>
  </div>`).join("");
  list.querySelectorAll("button[data-legacy]").forEach(button => {
    button.addEventListener("click", async () => {
      const profile = button.dataset.legacy;
      const ok = await confirmAction("Importer cette sauvegarde", `<p>La sauvegarde <b>${escapeHtml(profile)}</b> sera copiée dans le profil Mzz actif.</p><p class="modal-note">L’original n’est ni déplacé ni supprimé. La progression actuelle du profil Mzz est conservée.</p>`, "Importer");
      if (!ok) return;
      try {
        const result = await invoke("import_legacy_save", { profile, settings: collectSettings() });
        toast(typeof result === "string" && result ? result : t('saves.imported'));
        await refreshSavesPage();
      } catch (error) { toast(String(error?.message ?? error)); }
    });
  });
}

$("sv-open").addEventListener("click", () => invoke("open_saves").catch(error => toast(String(error?.message ?? error))));
$("sv-import").addEventListener("click", async () => {
  try { await invoke("import_saves"); toast(t('saves.imported')); await refreshSavesPage(); }
  catch (error) { toast(String(error?.message ?? error)); }
});
$("sv-export").addEventListener("click", async () => {
  try { await invoke("export_saves"); toast(t('saves.exported')); }
  catch (error) { toast(String(error?.message ?? error)); }
});
