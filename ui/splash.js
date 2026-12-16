const step = document.getElementById("splash-step");

function setStep(value) {
  if (typeof value === "string" && value.trim()) {
    step.textContent = value.trim();
  }
}

window.setStep = setStep;
