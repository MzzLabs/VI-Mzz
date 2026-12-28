/* The launcher reports file state. The runtime can report actual loads. */
const modIds = ["spotify", "garage", "pics", "kerosene", "chainsaw", "homestead", "pets", "exchange"];
let playOptions = null;
let modsStatus = null;
let modsPending = false;
let modsError = "";

function renderMods() {
  const master = $("mods-master");
  const extras = modsStatus?.local_plugins || [];
  const count = modIds.filter(id => modsStatus?.[id]).length + extras.filter(p => p.enabled).length;
  const locked = !modsStatus?.available || modsStatus.running || gameRunning;
  const missing = playOptions?.selected === "missing";
  const pinned = playOptions?.selected && !missing;
  const saveLocked = modsPending || modsStatus?.running || gameRunning || !playOptions;
  $("play-source").disabled = $("play-apply").disabled = saveLocked;
  $("play-open").disabled = modsPending || (!modsStatus?.available && !playOptions);
  const externalLocked = saveLocked;
  $("play-external").hidden = !playOptions?.can_pick_external;
  $("play-external").disabled = externalLocked;
  $("play-restore").hidden = !playOptions?.external;
  $("play-restore").disabled = externalLocked;
  master.checked = count > 0;
  master.indeterminate = false;
  master.disabled = modsPending || locked;
  for (const id of modIds) {
    const input = $(`mod-${id}`);
    input.checked = Boolean(modsStatus?.[id]);
    const limited = modsStatus?.lmb && id !== "spotify" &&
      !(modsStatus.continued && id === "kerosene" && modsStatus.kerosene_available);
    input.disabled = modsPending || locked || limited;
    input.title = limited ? t("mods.unsupported") : "";
  }
  renderLocalPlugins(extras, modsPending || locked, pinned);
  $("mods-refresh").disabled = modsPending;
  $("mods-summary").textContent = !modsStatus
    ? t(modsPending ? "common.loading" : "mods.readError")
    : !modsStatus.available
      ? t("mods.unavailable")
      : modsStatus.running || gameRunning
        ? t("mods.running")
        : t("mods.count", { count }) + " · " + (missing ? t("mods.missingSave") : pinned ? "Partie indépendante" : modsStatus.continued ? t("mods.latestAuto") : t("mods.path." + (modsStatus.chainsaw ? "chainsaw" : modsStatus.kerosene ? "kerosene" : modsStatus.garage ? "garage" : "main")));
  $("mod-vise-status").textContent = modsStatus?.lmb || modsStatus?.available
    ? t(modsStatus.vise
      ? (modsStatus.continued ? "mods.visePresentContinued" : "mods.visePresent")
      : (modsStatus.continued ? "mods.viseMissingContinued" : "mods.viseMissing"))
    : t("common.unknown");
  const keroseneCopy = $("mod-kerosene-copy");
  if (keroseneCopy) keroseneCopy.textContent = t(modsStatus?.continued ? "mods.keroseneContinued" : "mods.kerosene");
  $("mods-protected").hidden = !modsStatus?.protected;
  if (modsStatus?.protected) $("mods-protected").textContent = modsStatus.continued
    ? t(pinned ? "mods.pinnedContinued" : "mods.protectedContinued")
    : pinned
    ? "Les interrupteurs conservent cette copie. Les éléments propres aux mods peuvent manquer quand ils sont désactivés."
    : "Mode automatique : chaque combinaison de menus utilise sa propre progression. Pour garder la même partie, choisis une copie ci-dessus.";
  $("mods-error").textContent = modsError;
  $("mods-error").hidden = !modsError;
}

function renderLocalPlugins(plugins, locked, pinned) {
  const box = $("mods-local");
  if (!box) return;
  box.replaceChildren();
  box.hidden = !plugins.length;
  for (const plugin of plugins) {
    // All names are display data. Never interpolate a file name into HTML.
    const row = document.createElement("div");
    row.className = "mods-row";
    const icon = document.createElement("span");
    icon.className = "mods-icon";
    icon.textContent = plugin.key.split(".").pop().toUpperCase();
    const copy = document.createElement("div");
    copy.className = "mods-copy";
    const title = document.createElement("h3");
    title.textContent = plugin.key;
    const hint = document.createElement("p");
    hint.textContent = t(plugin.conflict ? "mods.localConflict" :
      !pinned && !plugin.enabled ? "mods.localCopy" : "mods.localWarning");
    copy.append(title, hint);
    const label = document.createElement("label");
    label.className = "switch mods-switch";
    const input = document.createElement("input");
    input.type = "checkbox";
    input.setAttribute("role", "switch");
    input.setAttribute("aria-label", plugin.key);
    input.checked = plugin.enabled;
    input.disabled = locked || plugin.conflict || (!pinned && !plugin.enabled);
    input.addEventListener("change", async () => {
      if (modsPending || gameRunning) return;
      const enabled = input.checked;
      modsPending = true;
      modsError = "";
      renderMods();
      try {
        if (enabled && !(await openModal({
          title:t("mods.localConfirm"), html:"<p>"+escapeHtml(plugin.key)+"</p><p>"+escapeHtml(t("mods.localWarning"))+"</p>",
          okLabel:t("mods.localEnable"), cancelLabel:t("common.cancel")
        }))) return;
        modsStatus = await invoke("set_local_plugin", { key:plugin.key, enabled });
        await syncPlay();
      } catch (error) {
        modsError = launcherError(error);
        modsStatus = await invoke("mods_status").catch(() => null);
      } finally {
        modsPending = false;
        renderMods();
      }
    });
    label.append(input, document.createElement("span"));
    row.append(icon, copy, document.createElement("span"), label);
    box.append(row);
  }
}

async function refreshMods() {
  if (modsPending) return;
  modsPending = true;
  modsError = "";
  renderMods();
  try {
    modsStatus = await invoke("mods_status");
    playOptions = null;
    if (modsStatus.available || modsStatus.lmb) {
      try { playOptions = await invoke("play_choices"); }
      catch (error) { modsError = launcherError(error); }
    }
    renderChoices();
  } catch (error) {
    modsStatus = null;
    playOptions = null;
    renderChoices();
    modsError = launcherError(error);
  } finally {
    modsPending = false;
    renderMods();
  }
}

async function updateMods(id, enabled, input) {
  if (modsPending || !modsStatus?.available || modsStatus.running || gameRunning) {
    renderMods();
    return;
  }
  const requested = Object.fromEntries(modIds.map(mod => [
    mod, id === "master" || id === mod ? enabled : modsStatus[mod],
  ]));
  if (modsStatus.lmb) {
    for (const mod of modIds) {
      if (mod !== "spotify" && !(mod === "kerosene" && modsStatus.continued)) requested[mod] = false;
    }
    if (id === "master") {
      requested.spotify = enabled;
      if (modsStatus.continued) requested.kerosene = modsStatus.kerosene_available ? enabled : modsStatus.kerosene;
    }
  }
  if (id === "garage" && !enabled) requested.pics = requested.kerosene = requested.chainsaw = requested.exchange = false;
  if (enabled && !modsStatus.lmb && ["pics", "kerosene", "chainsaw", "exchange"].includes(id)) requested.garage = true;
  modsPending = true;
  modsError = "";
  renderMods();
  try {
    let confirmed = false;
    if (playOptions?.selected && modsStatus.garage && !requested.garage) {
      confirmed = await openModal({title:"Désactiver ViceGarage ?",html:"<p>Une sauvegarde sans ViceGarage peut entraîner la perte de véhicules. Utilise une autre copie pour jouer sans garages. Leonida Exchange sera aussi désactivé.</p>",okLabel:t("mods.confirmDisable"),cancelLabel:t("common.cancel"),danger:true});
      if (!confirmed) return;
    } else if (playOptions?.selected || modsStatus.continued) confirmed = true;
    else if (["chainsaw","kerosene","garage"].some(k => requested[k] !== modsStatus[k])) {
      confirmed = await openModal({
        title: t("mods.confirmTitle"),
        html: `<p><strong>${escapeHtml(t("mods.path." + (requested.chainsaw ? "chainsaw" : requested.kerosene ? "kerosene" : requested.garage ? "garage" : "main")))}</strong></p><p>${escapeHtml(t("mods.protected"))}</p>`,
        okLabel: t("mods.confirmDisable"),
        cancelLabel: t("common.cancel"),
        danger: true,
      });
      if (!confirmed) return;
    }
    modsStatus = await invoke("set_mods", { ...requested, confirmed, disableLocal: id === "master" && !enabled });
    await syncPlay();
  } catch (error) {
    modsError = launcherError(error);
    try {
      modsStatus = await invoke("mods_status");
      playOptions = await invoke("play_choices").catch(() => null);
      renderChoices();
    }
    catch { modsStatus = null; playOptions = null; renderChoices(); }
  } finally {
    modsPending = false;
    renderMods();
    if (!input.disabled && document.body.dataset.section === "mods") input.focus();
  }
}

$("mods-refresh").addEventListener("click", refreshMods);
for (const id of ["master", ...modIds]) {
  const input = id === "master" ? $("mods-master") : $(`mod-${id}`);
  input.addEventListener("change", () => updateMods(id, input.checked, input));
}
document.querySelectorAll("[data-mod-source]").forEach(button => {
  button.addEventListener("click", async () => {
    try { await invoke("mod_homepage", { id: button.dataset.modSource }); }
    catch (error) { toast(launcherError(error)); }
  });
});
window.addEventListener("mzz-language", () => { renderMods(); renderChoices(); });
renderMods();

function renderChoices() {
  const box = $("play-source");
  box.replaceChildren();
  $("play-active").textContent = "";
  if (!playOptions) {
    if (modsStatus?.lmb) {
      box.add(new Option("Données du profil actif",""));
      $("play-active").textContent = modsStatus.continued
        ? t("mods.readError")
        : "VISE · Seul Spotify Radio est géré ici. Les autres mods doivent être vérifiés pour ce moteur.";
    }
    return;
  }
  const {entries,selected,external} = playOptions;
  const named = {"data-mods":"Résidences","data":"Principale","data-garage":"Garage","data-kerosene":"Kerosene","data-chainsaw":"Tronçonneuse","data-bbc":"BBC"};
  const name = f => named[f] || "Copie " + f.slice(-6);
  const title = ({slot:s,folder:f}) => name(f)+" · "+s.slot+" · "+s.title+" · "+dateOf(s.saved_unix);
  function add(text,mode,key="") {
    const o = new Option(text, JSON.stringify({mode,key}));
    box.add(o);
  }
  if (external) {
    const option = new Option("Dossier externe · "+external, JSON.stringify({mode:"external-current",key:external}));
    option.disabled = true;
    box.add(option);
    box.selectedIndex = box.length-1;
  }
  if (entries.length) add((modsStatus.continued ? "Épingler la dernière partie · " : "Dernière partie · ")+title(entries[0]),"latest");
  add(modsStatus.continued ? t("mods.latestAuto") : modsStatus.lmb ? "Partie principale" : "Automatique · selon les mods","auto");
  if (!selected && !external) box.selectedIndex = box.length-1;
  if (selected === "missing" && !external) {
    const option = new Option(t("mods.missingSave"), JSON.stringify({mode:"missing"}));
    option.disabled = true;
    box.add(option);
    box.selectedIndex = box.length-1;
  }
  const seen = new Set();
  for (const entry of entries) {
    if ((entry.folder !== "data-mods" && !entry.folder.startsWith("data-play-")) || seen.has(entry.folder)) continue;
    seen.add(entry.folder);
    add("Reprendre · "+title(entry),"resume",entry.folder);
    if (entry.folder === selected) box.selectedIndex = box.length-1;
  }
  for (const {folder,slot} of entries)
    add("Copier · "+title({folder,slot}),"slot",slot.path+"|"+slot.sha256);
  const folder = selected || (modsStatus.continued && entries[0]?.folder) || (modsStatus.chainsaw ? "data-chainsaw" : modsStatus.kerosene ? "data-kerosene" : modsStatus.garage ? "data-garage" : "data");
  const current = entries.find(e=>e.folder===folder);
  $("play-active").textContent = selected==="missing" ? "Copie introuvable. Choisis une autre partie." :
    external ? "Active · Dossier Data externe · "+external :
    "Active · "+(current ? title(current) : name(folder))+" · "+folder;
}
async function syncPlay() {
  playOptions = null;
  renderChoices();
  trophiesSlot = "";
  ultimateSlot = "";
  playOptions = await invoke("play_choices");
  renderChoices();
  await Promise.allSettled([refreshHomeProgress(), refreshSaves(), refreshContainers(), refreshLatestUltimate()]);
  updateHome();
}
$("play-open").onclick = () => invoke("open_saves").catch(e=>toast(launcherError(e)));
$("play-apply").onclick = async () => {
  if (modsPending || !playOptions || gameRunning) return;
  const choice = JSON.parse($("play-source").value);
  if (choice.mode === "external-current" || choice.mode === "missing") return;
  modsPending = true;
  modsError = "";
  renderMods();
  try {
    await invoke("select_play_save",choice);
    await syncPlay();
    toast("Partie sélectionnée pour le prochain lancement.");
  } catch(e) { modsError = launcherError(e); }
  finally { modsPending=false;renderMods(); }
};

async function applyExternal(mode,key,message) {
  if (modsPending || !playOptions || gameRunning) return;
  modsPending = true;
  modsError = "";
  renderMods();
  try {
    await invoke("select_play_save",{mode,key});
    await syncPlay();
    toast(message);
  } catch(e) { modsError = launcherError(e); }
  finally { modsPending=false;renderMods(); }
}

$("play-external").onclick = async () => {
  if (modsPending || !playOptions?.can_pick_external || gameRunning) return;
  try {
    const key = await invoke("pick_folder");
    if (!key) return;
    const confirmed = await confirmAction(
      "Changer de dossier Data ?",
      `<p>${escapeHtml(key)}</p><p>Le prochain lancement utilisera ce dossier. La partie et les réglages actuels ne sont pas modifiés.</p>`,
      "Utiliser ce dossier"
    );
    if (confirmed) await applyExternal("external",key,"Dossier Data sélectionné pour le prochain lancement.");
  } catch(e) { modsError = launcherError(e); renderMods(); }
};

$("play-restore").onclick = async () => {
  if (modsPending || !playOptions?.external || gameRunning) return;
  try {
    const confirmed = await confirmAction(
      "Restaurer le dossier Data ?",
      "<p>Le dossier précédent sera utilisé au prochain lancement. Les sauvegardes ne sont pas fusionnées.</p>",
      "Restaurer"
    );
    if (confirmed) await applyExternal("restore-data","","Dossier Data précédent restauré.");
  } catch(e) { modsError = launcherError(e); renderMods(); }
};
