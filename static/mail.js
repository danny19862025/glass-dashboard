"use strict";

// Mail: connect an inbox with an app password, then list the newest emails.
// The shell signs in, keeps the password in Windows Credential Manager and
// reads only headers; this page never stores the password.

const MAIL_POLL_MS = 180000;
const MAIL_PROVIDERS = {
  gmail: { name: "Gmail", help: "Create one at myaccount.google.com/apppasswords (Google asks for 2-Step Verification first) and paste the 16 letters; spaces are fine." },
  icloud: { name: "iCloud Mail", help: "Create an app-specific password at account.apple.com, under Sign-In and Security." },
  yahoo: { name: "Yahoo Mail", help: "Create one in your Yahoo account, under Account security, Generate app password." },
  other: { name: "your mail", help: "Use your provider's IMAP server and an app password. Glass connects on port 993 with SSL unless you set another." },
};
const mailbox = { status: "off", message: "", emails: [] };
let mailProvider = "gmail";
let mailTimer = null;

function mailRow(email) {
  const li = document.createElement("li");
  li.className = "ai-row";
  const open = document.createElement("button");
  open.type = "button";
  open.className = `ai-item${email.unread ? " unread" : ""}`;
  const provider = state.mail && state.mail.provider;
  open.disabled = provider === "other";
  open.title = provider === "other" ? email.subject : `Open ${MAIL_PROVIDERS[provider].name}`;
  const mono = document.createElement("span");
  mono.className = "mono";
  mono.textContent = initials(email.from.replace(/[^\p{L}\p{N}\s]/gu, " ") || "?");
  const text = document.createElement("span");
  text.className = "ai-text";
  const from = document.createElement("strong");
  from.textContent = email.from;
  const subject = document.createElement("span");
  subject.className = "inbox-text";
  subject.textContent = email.subject;
  const meta = document.createElement("span");
  meta.textContent = email.time ? relativeTime(email.time) : "";
  text.append(from, subject, meta);
  open.append(mono, text);
  if (!open.disabled) open.addEventListener("click", () => sendShell(`page:${provider}`));
  li.append(open);
  return li;
}

function renderMail() {
  const connected = Boolean(state.mail);
  const busy = mailbox.status === "connecting";
  $("mail-connect").hidden = connected && !busy;
  $("mail-inbox").hidden = !connected || busy;
  $("mail-submit").disabled = busy;
  $("mail-submit").textContent = busy ? "Signing in…" : "Connect";
  document.querySelectorAll("#mail-provider button").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.provider === mailProvider)));
  $("mail-server").hidden = mailProvider !== "other";
  $("mail-help").textContent = MAIL_PROVIDERS[mailProvider].help;
  showMailError(!connected && mailbox.status === "error" ? mailbox.message : "");

  const unread = connected ? mailbox.emails.filter((e) => e.unread).length : 0;
  $("mail-dot").hidden = unread === 0;
  $("mail-dot").parentElement.title = unread ? `Mail (${unread} unread)` : "Mail";
  if (!connected) return;
  $("mail-label").textContent = state.mail.address;
  $("mail-open").hidden = state.mail.provider === "other";
  $("mail-open").textContent = `Open ${MAIL_PROVIDERS[state.mail.provider].name}`;
  const list = $("mail-list");
  if (mailbox.status === "error") return list.replaceChildren(messageRow(mailbox.message));
  if (!mailbox.emails.length) return list.replaceChildren(messageRow(mailbox.status === "ok" ? "Your inbox is empty." : "Reading your inbox…"));
  list.replaceChildren(...mailbox.emails.map(mailRow));
}

function showMailError(message) {
  $("mail-error").textContent = message;
  $("mail-error").hidden = !message;
}

// The account is saved by the shell once sign-in works; pick it up from there.
async function adoptSavedAccount() {
  const res = await fetch("/api/state");
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  state.mail = (await res.json()).mail;
  $("mail-password").value = "";
}

async function loadMail() {
  clearTimeout(mailTimer);
  try {
    const res = await fetch("/api/mail/recent");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    Object.assign(mailbox, { message: "" }, await res.json());
    if (mailbox.status === "ok" && !state.mail) await adoptSavedAccount();
  } catch (err) {
    console.error("could not read the inbox", err);
  }
  renderMail();
  const waiting = mailbox.status === "connecting" || mailbox.status === "loading";
  if (waiting || state.mail) mailTimer = setTimeout(loadMail, waiting ? 1000 : MAIL_POLL_MS);
}

async function connectMail(e) {
  e.preventDefault();
  const body = {
    address: $("mail-address").value.trim(),
    provider: mailProvider,
    host: $("mail-host").value.trim(),
    port: Number($("mail-port").value) || 0,
    password: $("mail-password").value,
  };
  showMailError("");
  try {
    const res = await fetch("/api/mail/connect", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
    if (!res.ok) return showMailError(await res.text());
    mailbox.status = "connecting";
    renderMail();
    mailTimer = setTimeout(loadMail, 800);
  } catch (err) {
    console.error("could not connect mail", err);
    showMailError("Could not start signing in.");
  }
}

async function disconnectMail() {
  try {
    const res = await fetch("/api/mail/disconnect", { method: "POST" });
    if (!res.ok) throw new Error(await res.text());
    state.mail = null;
    Object.assign(mailbox, { status: "off", message: "", emails: [] });
  } catch (err) {
    console.error("could not disconnect mail", err);
    mailbox.status = "error";
    mailbox.message = "Could not disconnect. Try again.";
  }
  renderMail();
}

async function refreshMail() {
  if (!state.mail) return;
  try {
    const res = await fetch("/api/mail/refresh", { method: "POST" });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
  } catch (err) {
    console.error("could not refresh the inbox", err);
  }
  clearTimeout(mailTimer);
  mailTimer = setTimeout(loadMail, 4000);
}

function bindMail() {
  document.querySelectorAll("#mail-provider button").forEach((b) => {
    b.addEventListener("click", () => {
      mailProvider = b.dataset.provider;
      renderMail();
    });
  });
  $("mail-form").addEventListener("submit", connectMail);
  $("mail-disconnect").addEventListener("click", disconnectMail);
  $("mail-open").addEventListener("click", () => sendShell(`page:${state.mail.provider}`));
  document.querySelector('.rail-btn[data-view="mail"]').addEventListener("click", refreshMail);
}
