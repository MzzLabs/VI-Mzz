(() => {
  const fields = new Map();
  const edits = new Map();
  const bindingFields = new Map();
  const bindingEdits = new Map();
  let resolved = {};
  let saved = {};
  let runtime = {};
  let applied = {};
  let bindings = {};
  let native = false;
  const nativePages = new Map([
    ["picture", "Picture"], ["lighting", "Lighting"], ["memory", "Memory"],
    ["framegen", "Frame Gen"], ["display", "Display"], ["stats", "Stats"],
    ["advanced", "Advanced"], ["tools", "Tools"], ["controls", "Controls"]
  ]);
  const descriptions = {
    VICTORY_MENU_S_RES: "Series S. La hauteur et le mode DLSS sont liés.",
    VICTORY_MENU_RES: "Series X.",
    VICTORY_MENU_DLSS: "Dépend de Streamline. En Series S, le mode suit aussi la hauteur interne.",
    VICTORY_MENU_FRAMEGEN: "Le changement en jeu dépend d’une chaîne DLSS FG déjà prête. FSR 3 est limité au 2×.",
    VICTORY_MENU_FG_TYPE: "La disponibilité dépend de la carte et des bibliothèques DLSS ou FidelityFX.",
    VICTORY_MFG_UNLOCKER: "Option du runtime pour RTX 20/30. Peut demander l’installation du module au démarrage.",
    VICTORY_BVH_BUILDER: "Expérimental, marqué lent et défectueux dans F1.",
    VICTORY_ASYNC_SUBMIT: "Utilisé pour Frame Generation lorsque THIN est désactivé.",
    VICTORY_THIN: "F1 signale un risque de visages manquants.",
  };
  const category = key => {
    if (/MNK|MOUSE|IME/.test(key)) return "Entrées";
    if (/DLSS|FRAMEGEN|FG_TYPE|MFG/.test(key)) return "Upscaling et génération d’images";
    if (/MENU_|FPS_LINE|PANEL|FULLSCREEN/.test(key)) return "Affichage";
    if (/AMBIENT|BVH|WATER|LEAVE_OUT|EARLY_DEPTH/.test(key)) return "Rendu";
    if (/COPY|VIEWS|TEXTURE|HEAP|BUFFERS|CONSTANTS/.test(key)) return "Mémoire et streaming";
    return "Soumission et performance";
  };
  function refresh() {
    for (const [key, { row, control, label, on }] of fields) {
      const raw = edits.get(key) ?? saved[key] ?? resolved[key];
      if (on) {
        control.indeterminate = raw === undefined || !row.values.some(([value]) => value === raw);
        control.checked = raw === on[0];
      } else if (raw === undefined) {
        control.selectedIndex = 0;
      } else {
        let option = [...control.options].find(option => option.dataset.unlisted === "true");
        if (!row.values.some(([value]) => value === raw)) {
          if (!option) {
            option = document.createElement("option");
            option.dataset.unlisted = "true";
            option.disabled = true;
            control.add(option);
          }
          option.value = raw;
          option.textContent = raw || "Valeur vide";
        } else {
          option?.remove();
        }
        control.value = raw;
      }
      const active = applied[key] ?? runtime[key];
      const behavior = row.editable === false ? "Géré par le runtime ou le launcher"
        : applied[key] !== undefined
          ? (saved[key] === undefined || active === saved[key] ? "Appliqué en direct" : "En attente du runtime")
          : row.live ? "Application directe si le runtime répond"
            : active !== undefined && saved[key] !== undefined && active !== saved[key]
              ? "En attente de redémarrage" : "Application au prochain démarrage si modifié";
      const value = resolved[key] ?? "—";
      label.textContent = `Demandé ${edits.get(key) ?? "—"} · Enregistré ${saved[key] ?? "—"} · Reçu ${runtime[key] ?? "—"} · Appliqué ${applied[key] ?? "—"} · Prévol ${value} · ${behavior}`;
    }
    $("f1-apply").disabled = edits.size === 0;
    for (const [key, input] of bindingFields) {
      if (document.activeElement !== input) input.value = bindingEdits.get(key) ?? bindings[key.toLowerCase()] ?? "";
    }
  }

  async function sync() {
    const result = await invoke("f1_values");
    saved = result.saved;
    runtime = result.received;
    applied = result.live;
    bindings = result.bindings;
    if (result.pending) $("f1-sync-status").textContent = "Modification en attente : ferme le menu F1 pour la transmettre.";
    else if (result.restart) $("f1-sync-status").textContent = result.restart;
    refresh();
  }

  async function setup() {
    const nativeRows = await invoke("darner_menu_schema");
    native = Array.isArray(nativeRows);
    if (native) {
      for (const id of ["console", "ambient", "relay"]) $(id).closest(".panel").hidden = true;
      $("new-graphics-profile").hidden = true;
      $("profile").disabled = true;
    }
    const response = native ? null : await fetch("./f1-schema.json");
    if (response && !response.ok) throw new Error("Schéma F1 indisponible");
    const groups = new Map();
    const rows = native ? nativeRows.sort((a, b) => [...nativePages.keys()].indexOf(a.page) - [...nativePages.keys()].indexOf(b.page))
      : await response.json();
    for (const row of rows) {
      const group = native ? nativePages.get(row.page) : category(row.key);
      if (!groups.has(group)) {
        const section = document.createElement("section");
        section.className = "panel";
        const heading = document.createElement("h3");
        heading.textContent = group;
        section.append(heading);
        $("f1-controls").append(section);
        groups.set(group, section);
      }
      const wrapper = document.createElement("div");
      wrapper.className = "setting-row";
      const copy = document.createElement("div");
      copy.className = "setting-copy";
      const name = document.createElement("b");
      name.textContent = row.label;
      const label = document.createElement("small");
      copy.append(name, label);
      if (row.help || descriptions[row.key]) {
        const description = document.createElement("small");
        description.textContent = row.help || descriptions[row.key];
        copy.append(description);
      }
      const on = row.values.length === 2 && row.values.find(([, name]) => name.toUpperCase() === "ON");
      const off = on && row.values.find(([, name]) => name.toUpperCase() === "OFF");
      const control = document.createElement(off ? "input" : "select");
      control.setAttribute("aria-label", row.label);
      control.disabled = row.editable === false;
      if (off) {
        control.type = "checkbox";
        control.setAttribute("role", "switch");
      } else {
        const placeholder = new Option("Défaut du runtime", "");
        placeholder.disabled = true;
        control.add(placeholder);
        for (const [value, name] of row.values) control.add(new Option(name, value));
      }
      control.addEventListener("change", () => {
        edits.set(row.key, off ? (control.checked ? on[0] : off[0]) : control.value);
        refresh();
      });
      wrapper.append(copy, control);
      groups.get(group).append(wrapper);
      fields.set(row.key, { row, control, label, on: off ? on : false });
    }
    const bindingsResponse = await fetch("./bindings-schema.json");
    if (!bindingsResponse.ok) throw new Error("Schéma des raccourcis indisponible");
    const schema = await bindingsResponse.json();
    const section = groups.get(native ? "Controls" : "Entrées");
    const heading = document.createElement("h3");
    heading.textContent = "Raccourcis clavier et souris";
    section.append(heading);
    const help = document.createElement("p");
    help.textContent = "Actifs lorsque Mouse and Keyboard est activé. Séparez les touches par des virgules. Les codes virtuels Windows au format 0xA2 sont acceptés.";
    section.append(help);
    for (const { key, label } of schema.bindings) {
      const row = document.createElement("label");
      row.className = "setting-row";
      const name = document.createElement("b");
      name.textContent = label;
      const input = document.createElement("input");
      input.type = key === "Sensitivity" ? "number" : "text";
      if (input.type === "number") {
        input.min = schema.min;
        input.max = schema.max;
        input.step = schema.step;
      }
      input.addEventListener("input", () => bindingEdits.set(key, input.value));
      row.append(name, input);
      section.append(row);
      bindingFields.set(key, input);
    }
    const saveBindings = document.createElement("button");
    saveBindings.className = "ghost";
    saveBindings.textContent = "Enregistrer les raccourcis";
    saveBindings.addEventListener("click", async () => {
      try {
        if (!bindingEdits.size) return;
        const result = await invoke("save_bindings", { changes: Object.fromEntries(bindingEdits) });
        bindingEdits.clear();
        bindings = result.bindings;
        refresh();
        $("f1-sync-status").textContent = "Raccourcis enregistrés.";
      } catch (error) { $("f1-sync-status").textContent = String(error); }
    });
    section.append(saveBindings);
    await sync();
    setInterval(() => {
      if (document.hasFocus() && !$("view-settings").hidden && $("tab-profil").classList.contains("active")) sync().catch(() => {});
    }, 2500);
  }

  window.refreshGraphics = sync;
  window.hasGraphicsEdits = () => edits.size > 0;
  window.saveGraphicsEdits = async () => {
    if (!edits.size) return;
    const result = await invoke("save_f1_values", { changes: Object.fromEntries(edits) });
    edits.clear();
    resolved = {};
    saved = result.saved;
    if (result.pending) $("f1-sync-status").textContent = "Demande transmise au runtime.";
    refresh();
  };
  $("f1-apply").addEventListener("click", async () => {
    try {
      await window.saveGraphicsEdits();
      if (!dirty) await refreshAll();
      refresh();
      if (!native) $("f1-sync-status").textContent = "Réglages enregistrés pour le prochain lancement.";
    } catch (error) { $("f1-sync-status").textContent = String(error); }
  });
  $("f1-preflight").addEventListener("click", async () => {
    try {
      if (!native) await saveSettings(false);
      const result = await invoke("runtime_preflight", { settings: collectSettings() });
      resolved = result.resolved;
      const identity = $("f1-identity");
      const switches = native ? ["DARNER_MENU_CONSOLE", "DARNER_MENU_S_RES", "DARNER_MENU_DLSS", "DARNER_MENU_RT"]
        : ["VICTORY_DUE_LIST", "VICTORY_WATCH_BATCH", "VICTORY_COPY_BATCH", "VICTORY_SNAPSHOT_LIMIT"];
      identity.hidden = false;
      identity.textContent = [result.profile, result.exe, result.sha256, result.data, ...switches.map(key => `${key}=${resolved[key] ?? "—"}`)].join("\n");
      refresh();
      $("f1-sync-status").textContent = "Prévol vérifié dans le processus runtime. Les fonctions graphiques restent soumises à l’initialisation du jeu.";
    } catch (error) { $("f1-sync-status").textContent = String(error); }
  });
  setup().catch(error => { $("f1-sync-status").textContent = String(error); });
})();
