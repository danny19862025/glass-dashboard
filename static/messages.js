"use strict";

// Messages section: open WhatsApp, Telegram, Phone Link or Google Messages, and
// start a chat with a saved contact (WhatsApp with a draft typed in). These apps
// do not let other apps read chats, so nothing is read back; the user sends there.

const MAX_CONTACTS = 30;
const MAX_DRAFT = 2000;
const INBOX_POLL_MS = 20000;
const APP_MONO = { whatsapp: "WA", telegram: "TG", phonelink: "PL" };

// Recent messages come from the notifications Windows keeps, read by the shell
// once the user turns this on. They are never saved.
const inbox = { status: "off", message: "", messages: [] };
let inboxTimer = null;

function inboxRow(m) {
  const li = document.createElement("li");
  li.className = "ai-row";
  const open = document.createElement("button");
  open.type = "button";
  open.className = "ai-item";
  open.disabled = !m.page;
  open.title = m.page ? `Open ${m.app}` : m.app;
  const mono = document.createElement("span");
  mono.className = "mono";
  mono.textContent = APP_MONO[m.page] || m.app.slice(0, 2);
  const text = document.createElement("span");
  text.className = "ai-text";
  const sender = document.createElement("strong");
  sender.textContent = m.sender;
  const body = document.createElement("span");
  body.className = "inbox-text";
  body.textContent = m.text;
  const meta = document.createElement("span");
  meta.textContent = `${m.app} · ${relativeTime(m.time)}`;
  text.append(sender, body, meta);
  open.append(mono, text);
  if (m.page) open.addEventListener("click", () => sendShell(`page:${m.page}`));
  li.append(open);
  return li;
}

function inboxButton(label, onClick) {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "primary";
  btn.textContent = label;
  btn.addEventListener("click", onClick);
  return btn;
}

function renderInbox() {
  const list = $("inbox-list");
  $("inbox-off").hidden = !state.read_notifications;
  if (!state.read_notifications) {
    return list.replaceChildren(messageRow(
      "Show the latest messages from WhatsApp, Telegram, Phone Link and other messaging apps, read from Windows notifications on this computer only.",
      inboxButton("Show my recent messages", () => {
        state.read_notifications = true;
        inbox.status = "loading";
        commit();
        pollInbox(800);
      }),
    ));
  }
  if (inbox.status === "ask") {
    return list.replaceChildren(messageRow(
      "Windows asks before an app reads notifications. Allow it once and your recent messages show up here.",
      inboxButton("Allow", () => {
        sendShell("inbox:allow");
        pollInbox(2000);
      }),
    ));
  }
  if (inbox.status === "denied") {
    return list.replaceChildren(messageRow(
      "Windows is not letting Glass read notifications. Turn on notification access for apps, then come back.",
      inboxButton("Open Windows settings", () => sendShell("settings:notification-access")),
    ));
  }
  if (inbox.status === "error") return list.replaceChildren(messageRow(inbox.message));
  if (!inbox.messages.length) {
    const waiting = inbox.status !== "ok";
    return list.replaceChildren(messageRow(waiting ? "Reading notifications…" : "No message notifications right now. New ones show up here."));
  }
  list.replaceChildren(...inbox.messages.map(inboxRow));
}

async function loadInbox() {
  clearTimeout(inboxTimer);
  try {
    const res = await fetch("/api/messages/recent");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    Object.assign(inbox, { message: "" }, await res.json());
  } catch (err) {
    console.error("could not read recent messages", err);
  }
  renderInbox();
  const settled = ["ok", "error", "ask", "denied"].includes(inbox.status);
  if (state.read_notifications) pollInbox(settled ? INBOX_POLL_MS : 1500);
}

function pollInbox(delay) {
  clearTimeout(inboxTimer);
  inboxTimer = setTimeout(loadInbox, delay);
}

async function refreshInbox() {
  if (!state.read_notifications) return;
  try {
    const res = await fetch("/api/messages/refresh", { method: "POST" });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
  } catch (err) {
    console.error("could not refresh recent messages", err);
  }
  pollInbox(600);
}

function initials(name) {
  const parts = name.trim().split(/\s+/);
  return (parts[0][0] + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase();
}

function contactRow(contact) {
  const li = document.createElement("li");
  li.className = "ai-row";
  const open = document.createElement("button");
  open.type = "button";
  open.className = "ai-item";
  open.title = `Open a WhatsApp chat with ${contact.name}`;
  const mono = document.createElement("span");
  mono.className = "mono";
  mono.textContent = initials(contact.name);
  const text = document.createElement("span");
  text.className = "ai-text";
  const strong = document.createElement("strong");
  strong.textContent = contact.name;
  const small = document.createElement("span");
  small.textContent = `+${contact.phone} · click for WhatsApp`;
  text.append(strong, small);
  open.append(mono, text);
  open.addEventListener("click", () => sendShell(`wa:${contact.phone}`));
  const telegram = actionButton(`Open ${contact.name} in Telegram`, "M20.5 3.5 3.5 10.5l6.5 3 3 6.5zM20.5 3.5l-10.5 10", () => {
    sendShell(`tg:${contact.phone}`);
  });
  li.append(open, telegram, actionButton(`Remove ${contact.name}`, "M6 6l12 12M18 6 6 18", () => {
    state.contacts = state.contacts.filter((c) => c.id !== contact.id);
    commit();
  }));
  return li;
}

function renderMessages() {
  const contacts = [...(state.contacts || [])].sort((a, b) => a.name.localeCompare(b.name));
  $("contact-list").replaceChildren(...contacts.map(contactRow));
  if (!contacts.length) $("contact-list").append(emptyItem("Add the people you message most, then send them a WhatsApp message from here."));

  const select = $("msg-to");
  const keep = select.value;
  select.replaceChildren(...contacts.map((c) => new Option(c.name, c.id)));
  if (contacts.some((c) => c.id === keep)) select.value = keep;
  $("msg-form").hidden = !contacts.length;
  renderInbox();
}

// Accepts "+61 400 111 222" or "0061 400 111 222"; local numbers starting with 0 are refused
// because WhatsApp links need the country code.
function phoneDigits(raw) {
  const digits = raw.replace(/[\s().-]/g, "").replace(/^\+/, "").replace(/^00/, "");
  if (!/^\d+$/.test(digits)) return { error: "Use digits only, such as +61 400 111 222." };
  if (digits.startsWith("0")) return { error: "Start with the country code, such as +61 for Australia." };
  if (digits.length < 6 || digits.length > 15) return { error: "That number is too short or too long." };
  return { digits };
}

function showContactError(message) {
  $("contact-error").textContent = message;
  $("contact-error").hidden = !message;
}

function addContact(e) {
  e.preventDefault();
  const name = $("contact-name").value.trim();
  const { digits, error } = phoneDigits($("contact-phone").value);
  const problem = !name ? "Give the contact a name."
    : error ? error
    : state.contacts.some((c) => c.phone === digits) ? "That number is already saved."
    : state.contacts.length >= MAX_CONTACTS ? `You can save up to ${MAX_CONTACTS} contacts.`
    : "";
  showContactError(problem);
  if (problem) return;
  state.contacts.push({ id: newId(), name: name.slice(0, 60), phone: digits });
  commit();
  $("contact-name").value = "";
  $("contact-phone").value = "";
  toggleContactForm(false);
}

function toggleContactForm(open) {
  $("contact-form").hidden = !open;
  $("contact-toggle").setAttribute("aria-expanded", String(open));
  $("contact-toggle").textContent = open ? "Cancel" : "Add contact";
  if (open) $("contact-name").focus();
  else showContactError("");
}

function sendDraft(e) {
  e.preventDefault();
  const contact = state.contacts.find((c) => c.id === $("msg-to").value);
  if (!contact) return;
  const draft = $("msg-text").value.trim().slice(0, MAX_DRAFT);
  sendShell(draft ? `wa:${contact.phone}\n${draft}` : `wa:${contact.phone}`);
  $("msg-text").value = "";
}

function bindMessages() {
  $("contact-toggle").addEventListener("click", () => toggleContactForm($("contact-form").hidden));
  $("contact-form").addEventListener("submit", addContact);
  $("msg-form").addEventListener("submit", sendDraft);
  $("inbox-off").addEventListener("click", () => {
    state.read_notifications = false;
    inbox.messages = [];
    commit();
  });
  document.querySelector('.rail-btn[data-view="messages"]').addEventListener("click", refreshInbox);
  $("msg-text").addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.ctrlKey) sendDraft(e);
  });
  // Message tiles here and the links in Settings name a page; the shell holds the address.
  document.querySelectorAll("[data-page]").forEach((btn) => {
    btn.addEventListener("click", () => sendShell(`page:${btn.dataset.page}`));
  });
}
