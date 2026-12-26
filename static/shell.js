"use strict";

// Sidebar behaviour and the bridge to the native window. The shell injects
// window.__glass and window.ipc; opened in a plain browser, both are missing
// and the window controls simply do nothing.

let currentView = null;
// How far the pointer moves on the minimized button before a click becomes a drag.
const DRAG_THRESHOLD_PX = 4;


function sendShell(msg) {
  if (window.ipc) window.ipc.postMessage(msg);
}

// Clicking a closed section opens the panel; clicking the open section again,
// or Esc, folds it back into the sidebar. The shell resizes
// and reshapes the window, then calls window.glassLayout to confirm.
function toggleView(name) {
  if (currentView === name) {
    collapse();
    return;
  }
  const last = currentView;
  const wasClosed = last === null;
  currentView = name;
  motion.cancelFold();
  showView(name);
  motion.arrive(name, last);
  if (name === "search") $("search-input").focus();
  if (!wasClosed) return;
  if (window.ipc) sendShell("open");
  else window.glassLayout(true, false, undefined, false);
}

// The shell hides the panel at once, so the Animated look folds it first.
function collapse() {
  currentView = null;
  motion.fold(() => {
    if (window.ipc) sendShell("collapse");
    else window.glassLayout(false, document.body.classList.contains("rail-right"));
  });
}

// Pins the folded sidebar to the right (or bottom) edge of the window before
// the shell grows it, so the sidebar stays put on screen while the panel opens.
window.glassSide = (flipped) => {
  document.body.classList.toggle("rail-right", flipped);
};

// Minimized, only the arrow button is left; clicking it again brings the sidebar back.
function toggleMinimized() {
  const minimized = !document.body.classList.contains("minimized");
  window.glassLayout(false, document.body.classList.contains("rail-right"), undefined, minimized);
  sendShell(minimized ? "minimize:on" : "minimize:off");
}

function setMinimized(minimized) {
  document.body.classList.toggle("minimized", minimized);
  const btn = $("minimize");
  btn.title = minimized ? "Show Glass (drag to move)" : "Minimize";
  btn.setAttribute("aria-label", minimized ? "Show Glass" : "Minimize");
  btn.setAttribute("aria-expanded", String(!minimized));
}

// flipped: the panel sits left of a vertical sidebar, or above a horizontal bar.
// horizontal and minimized are left out when they stay as they are.
window.glassLayout = (open, flipped, horizontal, minimized) => {
  document.body.classList.toggle("open", open);
  document.body.classList.toggle("rail-right", flipped);
  if (horizontal !== undefined) setOrientation(horizontal);
  if (minimized !== undefined) setMinimized(minimized);
  if (!open) {
    currentView = null;
    showView(null);
  }
};

function showView(name) {
  document.querySelectorAll(".rail-btn[data-view]").forEach((btn) => {
    const active = btn.dataset.view === name;
    btn.classList.toggle("active", active);
    if (active) btn.setAttribute("aria-current", "page");
    else btn.removeAttribute("aria-current");
  });
  document.querySelectorAll(".view").forEach((view) => { view.hidden = view.id !== `view-${name}`; });
  // Each block of the section slides in a beat after the one above it.
  const shown = name && $(`view-${name}`);
  if (shown) [...shown.children].forEach((el, i) => el.style.setProperty("--i", String(Math.min(i, 8))));
}

function renderRail() {
  const open = state.tasks.filter((t) => !t.done).length;
  $("task-dot").hidden = open === 0;
  $("task-dot").parentElement.title = open ? `Tasks (${open} open)` : "Tasks";
  $("focus-dot").hidden = !(state.focus[dayKey()] > 0);
  $("brand").title = "Drag to move";
}

function ripple(e) {
  const host = e.currentTarget;
  const rect = host.getBoundingClientRect();
  const size = Math.max(rect.width, rect.height);
  const wave = document.createElement("span");
  wave.className = "ripple";
  wave.style.width = wave.style.height = `${size}px`;
  wave.style.left = `${e.clientX - rect.left - size / 2}px`;
  wave.style.top = `${e.clientY - rect.top - size / 2}px`;
  host.append(wave);
  wave.addEventListener("animationend", () => wave.remove());
}

function bindToggle(id, initial, labels, message) {
  const btn = $(id);
  let on = initial;
  const show = () => {
    btn.setAttribute("aria-pressed", String(on));
    btn.title = on ? labels[1] : labels[0];
    btn.setAttribute("aria-label", btn.title);
  };
  show();
  btn.addEventListener("click", () => {
    on = !on;
    show();
    sendShell(message(on));
  });
}

// The page draws the tint; the shell only remembers it. Messages are sent at
// most once per frame while the slider is dragged.
function bindGlassSettings(shell) {
  const slider = $("tint");
  const show = (value) => {
    document.documentElement.style.setProperty("--tint", String(value / 100));
    $("tint-value").textContent = `${value}%`;
  };
  slider.value = String(shell.tint || 0);
  show(Number(slider.value));

  let pending = false;
  slider.addEventListener("input", () => {
    show(Number(slider.value));
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      sendShell(`tint:${slider.value}`);
    });
  });
  slider.addEventListener("change", () => sendShell(`tint:${slider.value}`));
}

// The shell changes the Windows sign-in entry, then reports back through
// window.glassStartup with what is actually set.
function bindStartup(shell) {
  const box = $("startup");
  box.checked = Boolean(shell.startup);
  box.disabled = !window.ipc;
  box.addEventListener("change", () => {
    box.disabled = true;
    sendShell(box.checked ? "startup:on" : "startup:off");
  });
}

window.glassStartup = (on, error) => {
  $("startup").checked = on;
  $("startup").disabled = false;
  $("startup-error").textContent = error || "";
  $("startup-error").hidden = !error;
};

function setOrientation(horizontal) {
  document.body.classList.toggle("horizontal", horizontal);
  document.querySelectorAll("#layout-toggle button").forEach((b) => {
    b.setAttribute("aria-pressed", String((b.dataset.layout === "horizontal") === horizontal));
  });
}

function bindLayoutToggle(shell) {
  setOrientation(Boolean(shell.horizontal));
  document.querySelectorAll("#layout-toggle button").forEach((b) => {
    b.disabled = !window.ipc;
    b.addEventListener("click", () => sendShell(`layout:${b.dataset.layout}`));
  });
}

// The whole sidebar moves the widget, buttons included. The drag only starts
// once the pointer has really moved, to leave clicks alone.
function bindRailDrag() {
  const rail = document.querySelector(".rail");
  let pressed = null;
  let dragged = false;
  rail.addEventListener("mousedown", (e) => {
    dragged = false;
    pressed = e.button === 0 ? { x: e.screenX, y: e.screenY } : null;
  });
  window.addEventListener("mousemove", (e) => {
    if (!pressed) return;
    if (!(e.buttons & 1)) {
      pressed = null;
      return;
    }
    if (Math.hypot(e.screenX - pressed.x, e.screenY - pressed.y) < DRAG_THRESHOLD_PX) return;
    pressed = null;
    dragged = true;
    sendShell("drag");
  });
  // Caught on the way down, before the button under the pointer sees it.
  rail.addEventListener("click", (e) => {
    pressed = null;
    // detail is 0 for a keyboard press, which never follows a drag.
    if (!dragged || e.detail === 0) return;
    e.preventDefault();
    e.stopPropagation();
  }, true);
  // The profile picture would otherwise start an image drag instead.
  rail.addEventListener("dragstart", (e) => e.preventDefault());
}

// On Linux the page grows with the desktop's font size; the shell sizes the
// window and its click area to match. Reported now and whenever it changes.
function reportZoom() {
  sendShell(`zoom:${window.devicePixelRatio}`);
  window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`).addEventListener("change", reportZoom, { once: true });
}

function bindShell() {
  const shell = window.__glass || {};
  document.body.classList.toggle("fixed", Boolean(shell.fixed));
  if (shell.fixed) reportZoom();
  bindStartup(shell);
  bindLayoutToggle(shell);
  bindMotion(shell);

  document.querySelectorAll(".rail-btn[data-view]").forEach((btn) => {
    btn.addEventListener("click", () => toggleView(btn.dataset.view));
  });
  document.querySelectorAll(".rail-btn, .primary, .ai-tile").forEach((el) => el.addEventListener("click", ripple));
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && currentView) collapse();
  });

  bindToggle("pin", Boolean(shell.onTop), ["Float on top", "Stop floating on top"], (on) => (on ? "pin:on" : "pin:off"));
  bindGlassSettings(shell);
  $("close").addEventListener("click", () => sendShell("close"));

  $("minimize").addEventListener("click", toggleMinimized);
  bindRailDrag();
  document.querySelectorAll(".head[data-drag]").forEach((region) => {
    region.addEventListener("mousedown", (e) => {
      if (e.button !== 0 || e.target.closest("button")) return;
      e.preventDefault();
      sendShell("drag");
    });
  });
  // Belt and braces for the overflow: clip rule: snap back any stray scroll.
  window.addEventListener("scroll", () => window.scrollTo(0, 0));
}
