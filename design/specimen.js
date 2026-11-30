// Specimen helpers: icons from the real sprite, color and type tables, the dark twin of the
// light panel, and a drawn keyboard for the phone mock. Not shipped with the app.
const SPRITE = "../crates/ui/assets/icons.svg";
const ROLES = [
  "primary", "on-primary", "primary-container", "on-primary-container",
  "secondary", "secondary-container", "tertiary", "tertiary-container",
  "error", "error-container", "inverse-surface", "inverse-primary",
  "surface-container-lowest", "surface", "surface-container-low", "surface-container",
  "surface-container-high", "surface-container-highest", "on-surface", "on-surface-variant",
  "outline", "outline-variant",
];
const EXTENDED = ["idea", "draft", "revised", "final"];
const TYPES = [
  ["display-large", "Fair copy"],
  ["display-medium", "Nightfall"],
  ["display-small", "Part One"],
  ["headline-large", "Harbour lights"],
  ["headline-medium", "Notes for the end"],
  ["headline-small", "Nothing yet"],
  ["title-large", "Maren Holt, keeper"],
  ["title-medium", "Binder · 42 scenes"],
  ["title-small", "Loose ends"],
  ["body-large", "She wrote the letter twice, the second time in ink."],
  ["body-medium", "Last edited twelve minutes ago, on the phone."],
  ["body-small", "Synced with the folder remote at 21:40"],
  ["label-large", "Capture"],
  ["label-medium", "Wiki"],
  ["label-small", "4,210 words"],
];
const KEYS = ["qwertyuiop", "asdfghjkl", "⇧zxcvbnm⌫", ["?123", ",", "space", ".", "↵"]];

function expandIcons(root) {
  for (const slot of root.querySelectorAll("i[data-icon]")) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", `wa-icon ${slot.className}`.trim());
    svg.setAttribute("aria-hidden", "true");
    const use = document.createElementNS(svg.namespaceURI, "use");
    use.setAttribute("href", `${SPRITE}#i-${slot.dataset.icon}`);
    svg.append(use);
    slot.replaceWith(svg);
  }
}

function fillSwatches(panel) {
  const colors = ROLES.map((role) => [role, `--md-sys-color-${role}`])
    .concat(EXTENDED.map((name) => [name, `--wa-color-${name}`]));
  panel.querySelector("[data-swatches]").innerHTML = colors
    .map(([name, token]) => `<div class="spec-swatch" style="--c: var(${token})">`
      + `<i></i><b>${name}</b><code data-token="${token}"></code></div>`)
    .join("");
}

function fillTypes(host) {
  host.innerHTML = TYPES
    .map(([role, text]) => `<span>${role}</span><span class="wa-type-${role}">${text}</span>`)
    .join("");
}

function showValues(panel) {
  for (const code of panel.querySelectorAll("code[data-token]")) {
    code.textContent = getComputedStyle(code).getPropertyValue(code.dataset.token).trim();
  }
}

function drawKeyboard(host) {
  host.innerHTML = KEYS.map((row) => `<div>${[...row]
    .map((key) => `<span${key.length > 1 ? " class=\"wide\"" : ""}>${key}</span>`)
    .join("")}</div>`).join("");
}

const light = document.querySelector(".spec-grid > .spec-panel");
if (light) {
  fillSwatches(light);
  const dark = light.cloneNode(true);
  dark.dataset.theme = "dark";
  dark.querySelector("h2 span").textContent = "Dark";
  dark.querySelector("h2 i").dataset.icon = "dark_mode";
  light.after(dark);
  for (const panel of [light, dark]) showValues(panel);
}
const screen = new URLSearchParams(location.search).get("screen");
for (const phone of document.querySelectorAll(".phone")) {
  if (screen && phone.id !== screen) phone.remove();
}
document.querySelectorAll("[data-types]").forEach(fillTypes);
document.querySelectorAll("[data-keyboard]").forEach(drawKeyboard);
expandIcons(document);
