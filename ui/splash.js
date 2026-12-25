const step = document.getElementById("splash-step");

function setStep(value) {
  if (typeof value === "string" && value.trim()) {
    step.textContent = value.trim();
  }
}

window.setStep = setStep;

const updatePanel = document.getElementById("startup-update");
const install = document.getElementById("startup-install");
const later = document.getElementById("startup-later");

window.showStartupUpdate = ({ phase, version, message, percent }) => {
  const opening = updatePanel.hidden;
  document.body.classList.add("update-offered");
  document.getElementById("splash-animation").hidden = step.hidden = true;
  updatePanel.hidden = false;
  const working = phase === "installing";
  document.getElementById("startup-title").textContent = working ? "Installation de la mise à jour" :
    phase === "error" ? "Installation interrompue" : "Mise à jour disponible";
  const description = document.getElementById("startup-description");
  description.textContent = `VI Mzz Launcher ${version} · le launcher s’ouvrira après l’installation.`;
  description.hidden = working;
  const status = document.getElementById("startup-message");
  status.textContent = message;
  status.hidden = !message;
  const progress = document.getElementById("startup-progress");
  progress.hidden = !working;
  if (percent == null) progress.removeAttribute("value"); else progress.value = percent;
  install.textContent = phase === "error" ? "Réessayer" : "Installer la mise à jour";
  install.hidden = later.hidden = working;
  install.disabled = later.disabled = working;
  if (opening || phase === "error") install.focus();
};

async function choose(choice) {
  install.disabled = later.disabled = true;
  try { await window.__TAURI__.core.invoke("splash_update_choice", { choice }); }
  catch {
    install.disabled = later.disabled = false;
    const status = document.getElementById("startup-message");
    status.hidden = false;
    status.textContent = "Action indisponible. Réessaie.";
  }
}
install.onclick = () => choose("install");
later.onclick = () => choose("later");
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && !updatePanel.hidden && !later.disabled) later.click();
});
