/* The launcher reports file state. The runtime can report actual loads. */
const modIds = ["spotify", "garage", "pics", "kerosene", "chainsaw", "homestead", "pets", "exchange"];
let playOptions = null;
let modsStatus = null;
let modsPending = false;
let modsError = "";

function renderMods() {
  const master = $("mods-master");
  const count = modIds.filter(id => modsStatus?.[id]).length;
  const locked = !modsStatus?.available || modsStatus.running || gameRunning;
  const pinned = playOptions?.selected;
  $("play-source").disabled = $("play-apply").disabled = locked || modsPending || !playOptions;
  $("play-open").disabled = modsPending || (!modsStatus?.available && !playOptions);
  const externalLocked = locked || modsPending || !playOptions;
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
    input.disabled = modsPending || locked || (modsStatus?.lmb && id !== "spotify");
  }
  $("mods-refresh").disabled = modsPending;
  $("mods-summary").textContent = !modsStatus
    ? t(modsPending ? "common.loading" : "mods.readError")
    : !modsStatus.available
      ? t("mods.unavailable")
      : modsStatus.running || gameRunning
        ? t("mods.running")
        : t("mods.count", { count }) + " · " + (pinned ? "Partie indépendante" : t("mods.path." + (modsStatus.chainsaw ? "chainsaw" : modsStatus.kerosene ? "kerosene" : modsStatus.garage ? "garage" : "main")));
  $("mod-vise-status").textContent = modsStatus?.available
    ? t(modsStatus.vise ? "mods.visePresent" : "mods.viseMissing")
    : t("common.unknown");
  $("mods-protected").hidden = !modsStatus?.protected;
  if (modsStatus?.protected) $("mods-protected").textContent = pinned
    ? "Les interrupteurs conservent cette copie. Les éléments propres aux mods peuvent manquer quand ils sont désactivés."
    : "Mode automatique : chaque combinaison de menus utilise sa propre progression. Pour garder la même partie, choisis une copie ci-dessus.";
  $("mods-error").textContent = modsError;
  $("mods-error").hidden = !modsError;
}

async function refreshMods() {
  if (modsPending) return;
  modsPending = true;
  modsError = "";
  renderMods();
  try {
    modsStatus = await invoke("mods_status");
    playOptions = (modsStatus.available || modsStatus.lmb) ? await invoke("play_choices").catch(() => null) : null;
    renderChoices();
  } catch (error) {
    modsStatus = null;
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
    for (const mod of modIds) requested[mod] = mod === "spotify" && enabled;
  }
  if (id === "garage" && !enabled) requested.pics = requested.kerosene = requested.chainsaw = requested.exchange = false;
  if (enabled && ["pics", "kerosene", "chainsaw", "exchange"].includes(id)) requested.garage = true;
  modsPending = true;
  modsError = "";
  renderMods();
  try {
    let confirmed = false;
    if (playOptions?.selected && modsStatus.garage && !requested.garage) {
      confirmed = await openModal({title:"Désactiver ViceGarage ?",html:"<p>Une sauvegarde sans ViceGarage peut entraîner la perte de véhicules. Utilise une autre copie pour jouer sans garages. Leonida Exchange sera aussi désactivé.</p>",okLabel:t("mods.confirmDisable"),cancelLabel:t("common.cancel"),danger:true});
      if (!confirmed) return;
    } else if (playOptions?.selected) confirmed = true;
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
    modsStatus = await invoke("set_mods", { ...requested, confirmed });
    await syncPlay();
  } catch (error) {
    modsError = launcherError(error);
    try { modsStatus = await invoke("mods_status"); }
    catch { modsStatus = null; }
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
window.addEventListener("mzz-language", renderMods);
renderMods();

function renderChoices() {
  const box = $("play-source");
  box.replaceChildren();
  $("play-active").textContent = "";
  if (!playOptions) {
    if (modsStatus?.lmb) {
      box.add(new Option("Data du profil LMB",""));
      $("play-active").textContent = "VISE · Seul Spotify Radio est géré ici. Les autres mods requièrent une version compatible LMB.";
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
  if (entries.length) add("Dernière partie · "+title(entries[0]),"latest");
  add(modsStatus.lmb ? "Partie principale" : "Automatique · selon les mods","auto");
  if (!selected && !external) box.selectedIndex = box.length-1;
  const seen = new Set();
  for (const entry of entries) {
    if ((entry.folder !== "data-mods" && !entry.folder.startsWith("data-play-")) || seen.has(entry.folder)) continue;
    seen.add(entry.folder);
    add("Reprendre · "+title(entry),"resume",entry.folder);
    if (entry.folder === selected) box.selectedIndex = box.length-1;
  }
  for (const {folder,slot} of entries)
    add("Copier · "+title({folder,slot}),"slot",slot.path+"|"+slot.sha256);
  const folder = selected || (modsStatus.chainsaw ? "data-chainsaw" : modsStatus.kerosene ? "data-kerosene" : modsStatus.garage ? "data-garage" : "data");
  const current = entries.find(e=>e.folder===folder);
  $("play-active").textContent = selected==="missing" ? "Copie introuvable. Choisis une autre partie." :
    external ? "Active · Dossier Data externe · "+external :
    "Active · "+(current ? title(current) : name(folder))+" · "+folder;
}
async function syncPlay() {
  if (!playOptions && modsStatus?.lmb) return;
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
  if (choice.mode === "external-current") return;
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
