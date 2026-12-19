"use strict";

// AI section: open an assistant, pinned chats and projects, and recent chats
// that the shell reads from Chrome or Edge history once the user allows it.
// Links only ever open through the shell, which re-checks them.

const SERVICES = { claude: ["Cl", "Claude"], gemini: ["Ge", "Gemini"], chatgpt: ["GP", "ChatGPT"] };
const AI_HOSTS = { "claude.ai": "claude", "gemini.google.com": "gemini", "chatgpt.com": "chatgpt", "chat.openai.com": "chatgpt" };
const MAX_PINS = 20;

const recent = { status: "off", message: "", chats: [] };
let recentTimer = null;

// Mirrors the shell's own check, so a bad link is caught before saving.
function serviceOf(url) {
  if (!url.startsWith("https://") || /\s/.test(url) || url.length > 2048) return null;
  const host = url.slice("https://".length).split(/[/?#]/)[0].toLowerCase();
  return AI_HOSTS[host] || null;
}

function relativeTime(ms) {
  const minutes = Math.round((Date.now() - ms) / 60000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function actionButton(label, iconPath, onClick) {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "ghost";
  btn.setAttribute("aria-label", label);
  btn.title = label;
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("class", "icon");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", iconPath);
  svg.append(path);
  btn.append(svg);
  btn.addEventListener("click", onClick);
  return btn;
}

function aiRow({ service, title, meta, url, action }) {
  const li = document.createElement("li");
  li.className = "ai-row";
  const open = document.createElement("button");
  open.type = "button";
  open.className = "ai-item";
  open.title = title;
  const mono = document.createElement("span");
  mono.className = "mono";
  mono.textContent = SERVICES[service][0];
  const text = document.createElement("span");
  text.className = "ai-text";
  const strong = document.createElement("strong");
  strong.textContent = title;
  const small = document.createElement("span");
  small.textContent = meta;
  text.append(strong, small);
  open.append(mono, text);
  open.addEventListener("click", () => sendShell(`open:${url}`));
  li.append(open);
  if (action) li.append(action);
  return li;
}

function messageRow(text, button) {
  const li = emptyItem(text);
  if (button) li.append(button);
  return li;
}

function renderPins() {
  const pins = [...state.ai_pins].sort((a, b) => b.created - a.created);
  $("pin-list").replaceChildren(...pins.map((pin) => aiRow({
    service: serviceOf(pin.url) || "claude",
    title: pin.title,
    meta: `${SERVICES[serviceOf(pin.url) || "claude"][1]} · pinned`,
    url: pin.url,
    action: actionButton(`Unpin ${pin.title}`, "M6 6l12 12M18 6 6 18", () => {
      state.ai_pins = state.ai_pins.filter((p) => p.id !== pin.id);
      commit();
    }),
  })));
  if (!pins.length) $("pin-list").append(emptyItem("Pin chats and projects you come back to."));
}

function pinLink(title, url) {
  if (state.ai_pins.some((p) => p.url === url)) return "That link is already pinned.";
  if (state.ai_pins.length >= MAX_PINS) return `You can pin up to ${MAX_PINS} links.`;
  state.ai_pins.push({ id: newId(), title: title.slice(0, 80), url, created: Date.now() });
  commit();
  return "";
}

function chatTitle(chat) {
  if (chat.title) return chat.title;
  return chat.kind === "project" ? "Untitled project" : `${SERVICES[chat.service][1]} chat`;
}

function renderRecent() {
  const list = $("recent-list");
  $("history-off").hidden = !state.read_history;
  if (!state.read_history) {
    const allow = document.createElement("button");
    allow.type = "button";
    allow.className = "primary";
    allow.textContent = "Show my recent chats";
    allow.addEventListener("click", () => {
      state.read_history = true;
      recent.status = "loading";
      commit();
      pollRecent(800);
    });
    return list.replaceChildren(messageRow(
      "List your latest Claude, Gemini and ChatGPT chats from Chrome or Edge history. It is read on this computer only.",
      allow,
    ));
  }
  if (recent.status === "error") return list.replaceChildren(messageRow(recent.message));
  if (!recent.chats.length) {
    const waiting = recent.status !== "ok";
    return list.replaceChildren(messageRow(waiting ? "Reading your browser history…" : "No recent chats found in Chrome or Edge."));
  }
  list.replaceChildren(...recent.chats.map((chat) => {
    const pinned = state.ai_pins.some((p) => p.url === chat.url);
    const pin = pinned ? null : actionButton(`Pin ${chatTitle(chat)}`, "M12 17v5M8 3h8l-1 6 3 3v2H6v-2l3-3z", () => {
      showPinError(pinLink(chatTitle(chat), chat.url));
    });
    return aiRow({
      service: chat.service,
      title: chatTitle(chat),
      meta: `${SERVICES[chat.service][1]} · ${relativeTime(chat.visited)}`,
      url: chat.url,
      action: pin,
    });
  }));
}

function renderAi() {
  renderPins();
  renderRecent();
}

async function loadRecent() {
  try {
    const res = await fetch("/api/ai/recent");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    Object.assign(recent, { message: "" }, await res.json());
  } catch (err) {
    console.error("could not read recent chats", err);
  }
  renderRecent();
  if (state.read_history && recent.status !== "ok" && recent.status !== "error") pollRecent(1500);
}

function pollRecent(delay) {
  clearTimeout(recentTimer);
  recentTimer = setTimeout(loadRecent, delay);
}

async function refreshRecent() {
  if (!state.read_history) return;
  try {
    const res = await fetch("/api/ai/refresh", { method: "POST" });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
  } catch (err) {
    console.error("could not refresh recent chats", err);
  }
  pollRecent(600);
}

function showPinError(message) {
  $("pin-error").textContent = message;
  $("pin-error").hidden = !message;
}

function addPin(e) {
  e.preventDefault();
  const title = $("pin-title").value.trim();
  const url = $("pin-url").value.trim();
  const problem = !title ? "Give the link a name."
    : !serviceOf(url) ? "Paste an https:// link to a Claude, Gemini or ChatGPT chat or project."
    : pinLink(title, url);
  showPinError(problem);
  if (problem) return;
  $("pin-title").value = "";
  $("pin-url").value = "";
  togglePinForm(false);
}

function togglePinForm(open) {
  $("pin-form").hidden = !open;
  $("pin-toggle").setAttribute("aria-expanded", String(open));
  $("pin-toggle").textContent = open ? "Cancel" : "Pin a link";
  if (open) $("pin-title").focus();
  else showPinError("");
}

function bindAi() {
  document.querySelectorAll(".ai-tile[data-ai]").forEach((tile) => {
    tile.addEventListener("click", () => {
      state.ai_opened = { ...(state.ai_opened || {}), [tile.dataset.ai]: Date.now() };
      sendShell(`ai:${tile.dataset.ai}`);
      commit();
    });
  });
  $("pin-toggle").addEventListener("click", () => togglePinForm($("pin-form").hidden));
  $("pin-form").addEventListener("submit", addPin);
  $("history-off").addEventListener("click", () => {
    state.read_history = false;
    recent.chats = [];
    commit();
  });
  document.querySelector('.rail-btn[data-view="ai"]').addEventListener("click", refreshRecent);
  // Keep "2 h ago" labels and the list itself fresh while the widget sits open.
  setInterval(() => (state.read_history ? loadRecent() : renderRecent()), 60000);
}
