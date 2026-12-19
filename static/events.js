"use strict";

// Connected calendars (Google, iCloud, Outlook) read through their iCal links.
// The shell downloads them on a background thread; this file shows what it
// has, polls for updates and manages the list of links in Settings.

const CALENDAR_COLORS = ["#8cc4ff", "#7fd1ae", "#f2b880", "#f28b82", "#c9b6f2", "#e4e7eb"];
const MAX_CALENDARS = 10;
const POLL_WAITING_MS = 2000;
const POLL_IDLE_MS = 60000;

const feed = { events: [], status: {} };
let feedTimer = null;

async function loadEvents() {
  try {
    const res = await fetch("/api/events");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    feed.events = data.events;
    feed.status = Object.fromEntries(data.calendars.map((c) => [c.id, c]));
  } catch (err) {
    console.error("could not read calendar events", err);
  }
  renderCalendar();
  renderCalendarSettings();
  scheduleEventsPoll();
}

// Poll quickly while a calendar is still downloading, then settle to once a minute.
function scheduleEventsPoll() {
  clearTimeout(feedTimer);
  const waiting = state.calendars.some((c) => (feed.status[c.id] || {}).status !== "ok" && (feed.status[c.id] || {}).status !== "error");
  feedTimer = setTimeout(loadEvents, waiting ? POLL_WAITING_MS : POLL_IDLE_MS);
}

function calendarColor(id) {
  const source = state.calendars.find((c) => c.id === id);
  return source ? source.color : "var(--accent)";
}

function eventsOn(key) {
  const [y, m, d] = key.split("-").map(Number);
  const dayStart = new Date(y, m - 1, d).getTime();
  const dayEnd = new Date(y, m - 1, d + 1).getTime();
  const connected = new Set(state.calendars.map((c) => c.id));
  return feed.events.filter((e) => connected.has(e.calendar) && (e.start_date
    ? e.start_date <= key && key < e.end_date
    : e.start_ms < dayEnd && Math.max(e.end_ms, e.start_ms + 1) > dayStart));
}

function eventTime(event, key) {
  if (event.start_date) return "All day";
  const start = new Date(event.start_ms);
  if (dayKey(start) !== key) return "Ongoing";
  return start.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
}

function eventList(key) {
  const list = document.createElement("ul");
  list.className = "day-events";
  if (!state.calendars.length) {
    const li = document.createElement("li");
    const link = document.createElement("button");
    link.type = "button";
    link.className = "link";
    link.textContent = "Connect Google, Apple or Outlook calendars";
    link.addEventListener("click", openCalendarSettings);
    li.append(link);
    list.append(li);
    return list;
  }
  const events = eventsOn(key);
  if (!events.length) {
    list.append(emptyItem("Nothing on your calendars."));
    return list;
  }
  list.append(...events.map((event) => {
    const li = document.createElement("li");
    li.className = "event";
    li.style.setProperty("--event", calendarColor(event.calendar));
    const time = document.createElement("span");
    time.className = "event-time";
    time.textContent = eventTime(event, key);
    const title = document.createElement("span");
    title.className = "event-title";
    title.textContent = event.title;
    li.append(time, title);
    if (event.location) li.title = event.location;
    return li;
  }));
  return list;
}

function openCalendarSettings() {
  if (currentView !== "settings") toggleView("settings");
  $("calendar-settings").scrollIntoView({ block: "start" });
  $("cal-name").focus();
}

function sourceStatus(source) {
  const status = feed.status[source.id];
  if (!status || status.status === "loading") return ["Loading…", false];
  if (status.status === "error") return [status.message || "Could not load this calendar.", true];
  return [`Connected · ${status.count} event${status.count === 1 ? "" : "s"} loaded`, false];
}

function renderCalendarSettings() {
  const list = $("cal-sources");
  list.replaceChildren(...state.calendars.map((source) => {
    const li = document.createElement("li");
    li.className = "cal-source";
    const swatch = document.createElement("span");
    swatch.className = "cal-swatch";
    swatch.style.setProperty("--event", source.color);
    const text = document.createElement("span");
    text.className = "cal-source-text";
    const name = document.createElement("strong");
    name.textContent = source.name;
    const [message, isError] = sourceStatus(source);
    const status = document.createElement("small");
    status.textContent = message;
    status.classList.toggle("error-text", isError);
    text.append(name, status);
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "ghost";
    remove.setAttribute("aria-label", `Disconnect ${source.name}`);
    remove.title = "Disconnect";
    remove.innerHTML = '<svg viewBox="0 0 24 24" class="icon"><path d="M6 6l12 12M18 6 6 18"/></svg>';
    remove.addEventListener("click", () => {
      state.calendars = state.calendars.filter((c) => c.id !== source.id);
      commit();
    });
    li.append(swatch, text, remove);
    return li;
  }));
  list.hidden = !state.calendars.length;
  $("cal-refresh").hidden = !state.calendars.length;
  $("cal-form").querySelector("button").disabled = state.calendars.length >= MAX_CALENDARS;
}

function showCalendarError(message) {
  $("cal-error").textContent = message;
  $("cal-error").hidden = !message;
}

function addCalendar(e) {
  e.preventDefault();
  const name = $("cal-name").value.trim().slice(0, 60);
  const url = $("cal-url").value.trim();
  const problem = !name ? "Give the calendar a name, such as Work."
    : !/^(https|webcal):\/\/\S+$/i.test(url) ? "Paste a link that starts with https:// or webcal://."
    : state.calendars.some((c) => c.url === url) ? "That calendar is already connected."
    : state.calendars.length >= MAX_CALENDARS ? `You can connect up to ${MAX_CALENDARS} calendars.`
    : "";
  showCalendarError(problem);
  if (problem) return;
  const used = new Set(state.calendars.map((c) => c.color));
  const color = CALENDAR_COLORS.find((c) => !used.has(c)) || CALENDAR_COLORS[state.calendars.length % CALENDAR_COLORS.length];
  state.calendars.push({ id: newId(), name, url, color });
  $("cal-name").value = "";
  $("cal-url").value = "";
  commit();
  scheduleEventsPoll();
}

async function refreshCalendars() {
  try {
    const res = await fetch("/api/calendars/refresh", { method: "POST" });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    showCalendarError("");
    scheduleEventsPoll();
    setTimeout(loadEvents, 300);
  } catch (err) {
    console.error(err);
    showCalendarError("Could not start a refresh. Try again in a moment.");
  }
}

function bindCalendars() {
  $("cal-form").addEventListener("submit", addCalendar);
  $("cal-refresh").addEventListener("click", refreshCalendars);
}
