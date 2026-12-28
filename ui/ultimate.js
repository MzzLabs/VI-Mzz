let ultimateData;
let ultimateSlot = "";
// Compare only successive committed saves of one profile. Never persist manual marks as evidence.
function ultimateChanges(view, storage) {
  const slot = view.slots.find(item => item.sha256 === view.save_sha);
  if (!view.detailed || !slot || !slot.profile || !view.save_sha || !slot.saved_unix) return [];
  const key = "ultimate.confirmed.v1." + slot.profile;
  const previous = JSON.parse(storage.getItem(key) || "null");
  const ids = view.rewards.filter(item => item.obtained).map(item => item.id);
  if (previous?.sha === view.save_sha) {
    // A reader update can resolve a reward without any new gameplay.
    const added = (previous.added || []).filter(id => ids.includes(id));
    storage.setItem(key, JSON.stringify({...previous, ids, added}));
    return added;
  }
  if (previous && (previous.time > slot.saved_unix ||
      (previous.time === slot.saved_unix && previous.version >= slot.version))) return [];
  const added = previous ? ids.filter(id => !previous.ids.includes(id)) : [];
  storage.setItem(key, JSON.stringify({sha:view.save_sha, time:slot.saved_unix, version:slot.version, ids, added}));
  return added;
}

function refreshLatestUltimate() {
  ultimateSlot = "";
  return refreshUltimate();
}

let ultimateRequest = 0;
let editionState;
const ultimateDate = new Intl.DateTimeFormat("fr-FR", {
  day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit"
});
const ultimateCategories = {
  vehicles: ["Véhicules", "◇"], weapons: ["Armes", "⟐"], style: ["Style et personnalisation", "✧"],
  shops: ["Commerces", "▤"], activities: ["Activités", "◈"], properties: ["Propriétés et garages", "⌂"]
};
const ultimateRewardIcons = { fang: "✦", sara: "✂", "vintage-hair": "✂", "vintage-wrap": "▧",
  enduro: "🏍", kayak: "🛶", squalo: "⚓", "vintage-outfits": "♢" };
const ultimateSteps = {
  enduro: "Une fois que tu peux quitter la planque au chapitre 1, regarde sous la maison, dans l’allée.",
  kayak: "Au chapitre 1, passe derrière la maison de Jason et descends vers l’eau.",
  ganado: "Amène le Ganado de Jason chez Coastal Auto Care à Key Lento et ouvre la rubrique des kits complets.",
  girardi: "Avec Jason, ouvre le casier d’une Ammu-Nation et cherche la variante du Girardi ES9.",
  klose: "Avec Lucia, ouvre le casier d’une Ammu-Nation à partir du chapitre 2 et cherche la variante du Klose K17.",
  morgan: "À partir du chapitre 2, consulte le casier d’Ammu-Nation avec chacun des personnages.",
  dominator: "Après la visite du Mud Club avec Wyman, ouvre Exploration. Le garage de Paradise est à Watson Bay.",
  classic: "Après avoir récupéré le buggy, attends le message de Wyman, puis ouvre sa tâche dans Exploration.",
  stanier: "Au chapitre 3, ouvre Exploration pour trouver le Stanier et monte dans la voiture. Le garage de Shore Court est attribué à ce moment.",
  "vintage-outfits": "Après avoir récupéré le Stanier, ouvre la garde-robe de la résidence.",
  "vintage-hair": "Après avoir récupéré le Stanier, ouvre la rubrique Spéciales dans un salon.",
  "vintage-wrap": "Après avoir récupéré le Stanier, cherche le revêtement dans Modifier → Apparences chez Ammu-Nation."
};
const ultimateStages = {
  accessible: "Critères d’histoire remplis", obtained: "Confirmée dans la sauvegarde", manual: "Obtenue · suivi manuel", locked: "Chapitre à atteindre",
  requirements: "Condition à vérifier", unknown: "Accès selon l’histoire indéterminé", limited: "Chapitre dépassé"
};

async function refreshUltimate() {
  const request = ++ultimateRequest;
  try {
    const next = await invoke("ultimate_view", { slot: ultimateSlot || null });
    if (request !== ultimateRequest) return;
    if (ultimateSlot && !next.slots.some(slot => saveReference(slot) === ultimateSlot)) ultimateSlot = "";
    next.added = [];
    if (!ultimateSlot && !next.edition?.live) {
      try { next.added = ultimateChanges(next, window.localStorage); }
      catch { /* The catalogue still works if browser storage is unavailable. */ }
    }
    ultimateData = next;
    renderUltimate();
  } catch (error) {
    if (request === ultimateRequest) {
      $("ultimate-delta").hidden = true;
      $("ultimate-note").textContent = "Actualisation impossible. Données précédentes · " + launcherError(error);
    }
  }
}

const packStatusLabels = {
  recognized: "Reconnu par le runtime",
  not_recognized: "Licence non reconnue par le runtime",
  unverified: "Reconnaissance non vérifiée",
  incompatible: "Runtime incompatible",
  checking: "Aucune réponse du runtime pour ce pack",
  no_query: "Aucune requête observée pour ce pack",
  insufficient_log: "Journal insuffisant"
};

const editionLabels = {
  ultimate: "Ultimate Edition",
  standard: "Standard Edition"
};

function packStartupText(session, index, live) {
  const requested = session?.requested?.[index];
  if (typeof requested === "boolean") {
    return (live ? "Au démarrage" : "Dernier démarrage") + (requested ? " · pack demandé" : " · pack non demandé");
  }
  const declared = session?.declared?.[index];
  if (typeof declared !== "boolean") return live ? "Déclaration du moteur en attente" : "Déclaration indisponible";
  const prefix = live ? "Au démarrage" : "Dernier démarrage";
  return prefix + (declared ? " · pack déclaré par le moteur" : " · pack absent de la liste du moteur");
}

function showEdition(status) {
  if (status) editionState = status;
  if (!editionState) return;
  const { edition, live, version, packs, last_confirmed } = editionState;
  const known = packs.filter(p => ["recognized", "not_recognized"].includes(p.state));
  const count = known.filter(p => p.state === "recognized").length;
  if (known.length) $("ultimate-runtime").textContent =
    (live ? "Session en cours" : "Dernière session") + " · " + (version || "Runtime local") +
    " · " + count + " / 2 reconnus" + (known.length < 2 ? " · une réponse manque" : "") +
    ". Le chapitre et les coches manuelles ne confirment pas l’accès.";
  else $("ultimate-runtime").textContent = live ? "En attente des réponses du runtime…" : "Aucune réponse vérifiable pour cette version.";
  let changed = false;
  const badge = $("home-edition");
  const editionLabel = editionState.edition_evidence === "title_confirmed" ? (editionLabels[edition] || "") : "";
  badge.hidden = !editionLabel;
  badge.textContent = editionLabel && !live ? editionLabel + " · dernière session" : editionLabel;
  badge.dataset.edition = editionLabel ? edition : "";
  for (const [index, id] of ["ultimate", "vintage"].entries()) {
    const row = packs[index];
    const label = packStatusLabels[row.state];
    const pack = ultimateData?.packs.find(p => p.id === id);
    if (pack && pack.recognition !== row.state) {
      pack.recognition = row.state;
      changed = true;
    }
    const details = live ? [label] : ["Dernière session", label];
    const checked = row.at ? new Date(row.at) : null;
    if (checked && Number.isFinite(checked.getTime())) details.push(ultimateDate.format(checked));
    else {
      const previous = last_confirmed?.[index]?.responses?.[index];
      const priorDate = previous?.at ? new Date(previous.at) : null;
      if (priorDate && Number.isFinite(priorDate.getTime())) {
        details.push("Dernière réponse · " + packStatusLabels[previous.state] + " · " + ultimateDate.format(priorDate));
      }
    }
    const startup = $("ultimate-startup-" + id);
    if (startup) {
      const text = packStartupText(editionState.session, index, live);
      if (startup.textContent !== text) startup.textContent = text;
    }
    const indicator = $("ultimate-session-" + id);
    if (indicator) indicator.dataset.state = row.state;
    if (indicator && indicator.textContent !== details.filter(Boolean).join(" · ")) {
      indicator.textContent = details.filter(Boolean).join(" · ");
    }
    document.querySelectorAll('[data-ultimate-pack-state="' + id + '"]').forEach(node => {
      if (node.textContent !== label) node.textContent = label;
    });
  }
  if (changed) renderUltimateRewards();
}

$("home-edition").addEventListener("click", () => showSection("ultimate"));

function renderUltimate() {
  const view = ultimateData;
  if (!view) return;
  const packs = $("ultimate-packs");
  packs.replaceChildren(...view.packs.map((pack, index) => {
    const panel = document.createElement("article");
    panel.className = "ultimate-pack";
    const art = new Image();
    art.className = "ultimate-pack-art";
    art.alt = pack.name;
    art.dataset.packArt = pack.id === "ultimate" ? "ultimate" : "vintage";
    const fallback = document.createElement("h2");
    fallback.className = "ultimate-pack-art-fallback";
    fallback.textContent = pack.name;
    const image = window.mzzArtwork?.[art.dataset.packArt];
    art.hidden = !image;
    fallback.hidden = Boolean(image);
    art.addEventListener("error", () => { art.hidden = true; fallback.hidden = false; });
    if (image) art.src = image;
    const label = document.createElement("label");
    label.className = "ultimate-track";
    const track = document.createElement("input");
    track.type = "checkbox";
    track.checked = pack.tracked;
    track.setAttribute("aria-label", "Filtrer le catalogue sur " + pack.name);
    label.append(track, "Filtrer le catalogue sur ce pack");
    const status = document.createElement("small");
    status.className = "ultimate-pack-status";
    status.id = "ultimate-session-" + pack.id;
    const result = document.createElement("div");
    result.className = "ultimate-result";
    const confirmed = view.rewards.filter(item => item.pack === pack.id && item.obtained).length;
    result.textContent = !view.save_sha ? "Sauvegarde indisponible" :
      confirmed ? confirmed + (confirmed === 1 ? " acquisition confirmée" : " acquisitions confirmées") : "Aucune acquisition confirmée";
    if (view.save_sha) result.textContent = "Sauvegarde · " + result.textContent;
    panel.append(art, fallback);
    if (Array.isArray(view.lite1_packs)) {
      const option = document.createElement("label");
      option.className = "ultimate-track ultimate-next";
      const toggle = document.createElement("input");
      toggle.type = "checkbox";
      toggle.checked = view.lite1_packs[index];
      toggle.setAttribute("aria-label", pack.name + " au prochain lancement du jeu");
      option.append(toggle, "Demander au prochain démarrage");
      toggle.onchange = async () => {
        toggle.disabled = true;
        try {
          await invoke("set_lite1_pack", {pack: pack.id, enabled: toggle.checked});
          await refreshUltimate();
        } catch (error) {
          toggle.checked = !toggle.checked;
          toast(launcherError(error));
        } finally { toggle.disabled = false; }
      };
      panel.append(option);
    }
    if (!Array.isArray(view.lite1_packs) && view.archived_preferences?.[index]) {
      const pref = document.createElement("small");
      pref.className = "ultimate-sync";
      pref.textContent = ["MZZvice 2.1", "MZZvice 2.2", "MZZvice 2.3", "MZZvice 2.3 RC1", "MZZvice 2.3 RC2"].includes(view.runtime_version)
        ? "Version officielle sans prise en charge des packs. Préférence conservée pour les versions compatibles."
        : "Préférence Lite 1 conservée · sans effet sur ce moteur";
      panel.append(pref);
    }
    const startup = document.createElement("small");
    startup.className = "ultimate-sync";
    startup.id = "ultimate-startup-" + pack.id;
    panel.append(startup, status, result, label);
    track.onchange = async () => {
      track.disabled = true;
      try { await invoke("set_ultimate_tracking", { pack: pack.id, tracked: track.checked }); }
      catch (error) { track.checked = !track.checked; toast(launcherError(error)); }
      finally { await refreshUltimate(); track.disabled = false; }
    };
    return panel;
  }));
  const select = $("ultimate-slot");
  select.replaceChildren(new Option(view.slots.length ? "Dernière sauvegarde" : "Aucune sauvegarde lisible", ""),
    ...view.slots.map(slot => new Option(slot.slot + " · " + slot.title, saveReference(slot))));
  select.value = ultimateSlot;
  select.disabled = !view.slots.length;
  $("ultimate-chapter").textContent = view.chapter ?? "—";
  $("ultimate-accessible").textContent = view.chapter == null ? "—" : view.rewards.filter(reward => reward.stage === "accessible").length;
  const confirmed = view.rewards.filter(reward => reward.obtained).length;
  $("ultimate-count").textContent = confirmed ? String(confirmed) : "Aucune confirmée";
  const time = $("ultimate-time");
  const synced = new Date(view.synced_unix * 1000);
  time.dateTime = synced.toISOString();
  time.textContent = ultimateDate.format(synced);
  const selected = view.slots.find(item => item.sha256 === view.save_sha);
  const saveVersion = selected ? " · " + (selected.autosave ? "Automatique" : "Manuelle") +
    " · v" + selected.version + " · " + ultimateDate.format(new Date(selected.saved_unix * 1000)) : "";
  $("ultimate-note").textContent = view.slot
    ? view.slot + saveVersion + " · " + (view.mission || "Mission inconnue") + " · Les coches manuelles sont liées à cette version de la sauvegarde."
    : "Aucune sauvegarde lisible. Le catalogue reste consultable.";
  if (view.save_sha && !view.detailed) $("ultimate-note").textContent += " Lecture partielle. Comparaison suspendue.";
  const additions = view.rewards.filter(item => view.added.includes(item.id) && item.obtained);
  const delta = $("ultimate-delta");
  delta.hidden = !additions.length;
  delta.textContent = additions.length ? "Nouvelles confirmations · " + additions.map(item => item.name).join(" · ") : "";
  showEdition(view.edition);
  renderUltimateRewards();
}

function ultimateRewardLabel(reward, recognition) {
  if (reward.obtained) return ultimateStages.obtained;
  if (reward.manual) return "Signalée manuellement";
  if (reward.inventory_evidence || reward.collection_complete || reward.garage_present || reward.edition_vehicle_present)
    return "Indice dans la sauvegarde · à vérifier";

  if (reward.stage !== "accessible") return ultimateStages[reward.stage];
  if (recognition === "not_recognized") return "Chapitre atteint · accès au pack non reconnu";
  if (recognition !== "recognized") return "Chapitre atteint · accès au pack à vérifier";
  return "À chercher en jeu · acquisition non confirmée";
}

function renderUltimateRewards() {
  if (!ultimateData) return;
  const filter = $("ultimate-filter").value;
  const category = $("ultimate-category").value;
  const hideAfter = $("ultimate-spoilers").checked ? Infinity : (ultimateData.chapter ?? 1);
  const groups = new Map(ultimateData.packs.map(pack => [pack.id, []]));
  const bundles = { safehouse: "Véhicules de Jason", "weapon-variants": "Variantes d’armes custom", "vintage-style": "Tenues et coiffures" };
  let hidden = 0;
  const tracked = ultimateData.packs.filter(pack => pack.tracked).map(pack => pack.id);
  for (const reward of ultimateData.rewards) {
    if (tracked.length && !tracked.includes(reward.pack)) continue;
    const recognition = ultimateData.packs.find(pack => pack.id === reward.pack)?.recognition;
    const eligible = reward.stage === "accessible" && !reward.obtained && !reward.manual;
    const filterMatches = filter === "all"
      || (filter === "partial" && !reward.obtained && (reward.inventory_evidence || reward.collection_complete || reward.garage_present || reward.edition_vehicle_present))
      || (filter === "actionable" && eligible && recognition === "recognized")
      || (filter === "pack_check" && eligible && recognition !== "recognized")
      || (filter === "obtained" ? reward.obtained
        : filter === "manual" ? reward.manual && !reward.obtained
        : filter === reward.stage);
    if (!filterMatches || (category && category !== reward.category)) continue;
    if (reward.chapter != null && reward.chapter > hideAfter) { hidden++; continue; }
    groups.get(reward.pack)?.push(reward);
  }
  const list = $("ultimate-list");
  list.replaceChildren();
  for (const pack of ultimateData.packs) {
    const rewards = groups.get(pack.id);
    if (!rewards?.length) continue;
    const section = document.createElement("section");
    const title = document.createElement("h2");
    title.textContent = pack.name;
    section.append(title);
    for (const reward of rewards) {
      const row = document.createElement("details");
      row.className = "runtime-card ultimate-reward";
      const [tag, categoryIcon] = ultimateCategories[reward.category] || ["", "◇"];
      const icon = ultimateRewardIcons[reward.id] || categoryIcon;
      const limit = reward.last_chapter != null && reward.last_chapter === reward.chapter ? "Chapitre " + reward.chapter + " uniquement"
        : (reward.chapter ? "À partir du chapitre " + reward.chapter : "Chapitre non documenté");
      const conditions = [
        reward.location && ["Lieu", reward.location], reward.requires && ["Condition", reward.requires],
        reward.mission && ["Mission requise", reward.mission],
        reward.group && ["Ensemble", bundles[reward.group]],
        ["Rétroactivité", reward.retroactive == null ? "Non documentée" : reward.retroactive ? "Oui" : "Non"],
        reward.collection_complete && ["Collecte", "Mission de collecte terminée dans la sauvegarde"],
        reward.edition_vehicle_present && ["Véhicule", "Véhicule d’édition livré et inscrit dans l’inventaire"],
        reward.garage_present && ["Garage", reward.id === "stanier" ? "Shore Court enregistré dans les propriétés" : "Propriété correspondante inscrite dans la sauvegarde"],
        reward.inventory_evidence && ["Inventaire", reward.inventory_evidence],
        ["Accès selon l’histoire", ultimateStages[reward.stage]],
        ["Disponibilité en jeu", reward.obtained ? "Acquisition attestée pour cette sauvegarde" : "Non vérifiée en jeu"],
        reward.wyman_cars != null && ["Collection Wyman", reward.wyman_cars + " / 5 collectes enregistrées"],
        ["Acquisition", reward.obtained ? (reward.id === "classic" ? "Collection terminée selon les marqueurs de collecte" : "Mission de collecte terminée et véhicule livré présent")
          : reward.collection_complete ? "Collecte enregistrée. Possession actuelle non vérifiée."
          : "Non vérifiable automatiquement"]
      ].filter(Boolean);
      row.innerHTML = '<summary><span class="ultimate-icon" aria-hidden="true">' + icon + '</span><span class="ultimate-reward-name"><b>' + escapeHtml(reward.name)
        + '</b><small>' + escapeHtml(tag + " · " + limit) + '</small></span><span class="ultimate-stage">' + escapeHtml(ultimateRewardLabel(reward, pack.recognition)) + '</span></summary>'
        + '<div class="ultimate-detail"><p>' + escapeHtml(reward.original + " · " + reward.description) + '</p>'
        + (ultimateSteps[reward.id] ? '<p class="ultimate-action"><b>En jeu</b> · ' + escapeHtml(ultimateSteps[reward.id]) + '</p>' : '')
        + '<dl><dt>Pack</dt><dd data-ultimate-pack-state="' + escapeHtml(pack.id) + '">' + escapeHtml(packStatusLabels[pack.recognition]) + '</dd>' + conditions.map(([label, value]) => "<dt>" + label + "</dt><dd>" + escapeHtml(value) + "</dd>").join("") + '</dl>'
        + (reward.source === "ps5" ? '<small class="community-meta">Fiche de la boutique PS5</small>'
          : '<button type="button" class="ghost small" data-ultimate-source="' + escapeHtml(reward.source) + '">'
            + ({ rockstar: "Rockstar", guide: "GamesRadar", pushsquare: "Push Square" }[reward.source] || "Source") + ' ↗</button>')
        + '</div>';
      if (ultimateData.save_sha && !reward.obtained) {
        const saveSha = ultimateData.save_sha;
        const label = document.createElement("label");
        label.className = "ultimate-mark";
        const mark = document.createElement("input");
        mark.type = "checkbox";
        mark.checked = reward.manual;
        mark.setAttribute("aria-label", "Marquer comme obtenue · " + reward.name);
        mark.onchange = async () => {
          mark.disabled = true;
          try {
            await invoke("set_ultimate_acquisition", { saveSha, rewardId: reward.id, obtained: mark.checked });
            await refreshUltimate();
            const updated = document.getElementById("ultimate-reward-" + reward.id);
            if (updated && ultimateData.save_sha === saveSha) {
              updated.closest("details").open = true;
              updated.focus();
            }
          } catch (error) {
            mark.checked = !mark.checked;
            toast(launcherError(error));
          } finally {
            mark.disabled = false;
          }
        };
        mark.id = "ultimate-reward-" + reward.id;
        label.append(mark, " Marquer comme obtenue");
        row.querySelector(".ultimate-detail").append(label);
      }
      section.append(row);
    }
    list.append(section);
  }
  if (!list.childElementCount || hidden > 0) {
    const note = document.createElement("p");
    note.className = "community-meta";
    note.textContent = hidden ? hidden + " récompense(s) de chapitres futurs masquée(s)." : "Aucune récompense ne correspond aux filtres.";
    list.append(note);
  }
}

$("ultimate-refresh").addEventListener("click", refreshUltimate);
$("ultimate-slot").addEventListener("change", (event) => {
  ultimateSlot = event.target.value;
  refreshUltimate();
});
for (const id of ["ultimate-filter", "ultimate-category", "ultimate-spoilers"]) {
  $(id).addEventListener("change", renderUltimateRewards);
}
$("view-ultimate").addEventListener("click", async (event) => {
  const button = event.target.closest("[data-ultimate-source]");
  if (!button) return;
  try { await invoke("open_ultimate_source", { source: button.dataset.ultimateSource }); }
  catch (error) { toast(launcherError(error)); }
});
