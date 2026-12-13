/** One part of a card: a small heading in the ink of what it explains, and some text. */
export interface TipSection {
  /** A CSS color from `colors.ts`: the ink of the mark, link or underline it explains. */
  ink: string;
  heading: string;
  /** A name under the heading: a linked page's title. */
  title?: string;
  body: readonly string[];
}

/** A button on a card. `chip`: a choice such as a spelling suggestion, drawn as a pill. */
export interface TipAction {
  label: string;
  run: () => void;
  chip?: boolean;
}

/** What a card shows. */
export interface TipContent {
  sections: readonly TipSection[];
  actions: readonly TipAction[];
}

function text(tag: string, className: string, content: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = content;
  return node;
}

function section(part: TipSection): HTMLElement {
  const node = document.createElement("div");
  node.className = "cm-wa-tip-section";
  node.style.setProperty("--wa-tip-ink", part.ink);
  node.append(text("p", "cm-wa-tip-heading", part.heading));
  if (part.title) {
    node.append(text("p", "cm-wa-tip-title", part.title));
  }
  node.append(...part.body.map((line) => text("p", "cm-wa-tip-body", line)));
  return node;
}

function button(action: TipAction, done: () => void): HTMLButtonElement {
  const node = document.createElement("button");
  node.type = "button";
  node.className = action.chip ? "cm-wa-tip-chip" : "cm-wa-tip-action";
  node.textContent = action.label;
  node.addEventListener("mousedown", (event) => event.preventDefault());
  node.addEventListener("click", () => {
    done();
    action.run();
  });
  return node;
}

/** The nodes of a card; a button closes it (`done`) before it acts. */
export function drawCard(content: TipContent, done: () => void): HTMLElement[] {
  const nodes = content.sections.map(section);
  const chips = content.actions.filter((action) => action.chip);
  const others = content.actions.filter((action) => !action.chip);
  for (const [group, name] of [
    [chips, "cm-wa-tip-chips"],
    [others, "cm-wa-tip-actions"],
  ] as const) {
    if (group.length > 0) {
      const row = document.createElement("div");
      row.className = name;
      row.append(...group.map((action) => button(action, done)));
      nodes.push(row);
    }
  }
  return nodes;
}
