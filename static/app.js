"use strict";

const $ = (id) => document.getElementById(id);
const DIAL_LENGTH = 326.73;
const SAVE_DELAY_MS = 400;

let state = { name: "there", tasks: [], notes: [], focus: {}, ai_opened: {}, avatar_image: null, avatar_color: "#8cc4ff", calendars: [], ai_pins: [], read_history: false, weather: null, weather_unit: "c" };
let saveTimer = null;
let loaded = false;

function dayKey(date = new Date()) {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

function newId() {
  return crypto.randomUUID ? crypto.randomUUID() : `${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

// The status line stays hidden while saving works; it only shows problems.
function setSaveState(text, isError = false) {
  const el = $("save-state");
  el.textContent = isError ? text : "";
  el.classList.toggle("error", isError);
  el.hidden = !isError;
}

async function load() {
  const res = await fetch("/api/state");
  if (!res.ok) throw new Error(`load failed: HTTP ${res.status}`);
  state = await res.json();
  loaded = true;
  setSaveState("All changes saved");
}

async function save() {
  try {
    const res = await fetch("/api/state", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(state),
    });
    if (!res.ok) throw new Error(await res.text() || `HTTP ${res.status}`);
    setSaveState("All changes saved");
  } catch (err) {
    console.error(err);
    setSaveState("Not saved. Check that the data file is writable.", true);
  }
}

function commit() {
  render();
  // Never overwrite the data file with an empty state when the initial load failed.
  if (!loaded) return;
  setSaveState("Saving…");
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, SAVE_DELAY_MS);
}

function renderHeader() {
  const now = new Date();
  $("today").textContent = now.toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });
  const h = now.getHours();
  $("daypart").textContent = h < 12 ? "morning" : h < 18 ? "afternoon" : "evening";
  $("name").textContent = state.name || "there";
}

function lastSevenDays() {
  const days = [];
  for (let i = 6; i >= 0; i--) {
    const d = new Date();
    d.setDate(d.getDate() - i);
    days.push(d);
  }
  return days;
}

function renderStats() {
  const done = state.tasks.filter((t) => t.done).length;
  const week = lastSevenDays().reduce((sum, d) => sum + (state.focus[dayKey(d)] || 0), 0);
  $("stat-open").textContent = state.tasks.length - done;
  $("stat-done").textContent = done;
  $("stat-today").firstChild.textContent = state.focus[dayKey()] || 0;
  $("stat-week").firstChild.textContent = week;
}

function renderChart() {
  const days = lastSevenDays();
  const values = days.map((d) => state.focus[dayKey(d)] || 0);
  const max = Math.max(30, ...values);
  const chart = $("week-chart");
  chart.replaceChildren(...days.map((d, i) => {
    const bar = document.createElement("div");
    bar.className = "bar" + (i === 6 ? " today" : "");
    const value = document.createElement("span");
    value.className = "value";
    value.textContent = values[i];
    const fill = document.createElement("div");
    fill.className = "fill";
    fill.style.height = `${(values[i] / max) * 100}%`;
    const day = document.createElement("span");
    day.className = "day";
    day.textContent = d.toLocaleDateString(undefined, { weekday: "short" });
    bar.append(value, fill, day);
    return bar;
  }));
}

function emptyItem(text) {
  const li = document.createElement("li");
  li.className = "empty";
  li.textContent = text;
  return li;
}

function renderTasks() {
  const list = $("task-list");
  const tpl = $("task-tpl");
  const sorted = [...state.tasks].sort((a, b) => a.done - b.done || b.created - a.created);
  const open = state.tasks.filter((t) => !t.done).length;
  $("task-count").textContent = state.tasks.length ? `${open} of ${state.tasks.length} open` : "";

  if (!sorted.length) return list.replaceChildren(emptyItem("Nothing here yet. Add your first task above."));

  list.replaceChildren(...sorted.map((task) => {
    const li = tpl.content.firstElementChild.cloneNode(true);
    li.classList.toggle("done", task.done);
    li.querySelector(".title").textContent = task.title;
    const box = li.querySelector("input");
    box.checked = task.done;
    box.addEventListener("change", () => { task.done = box.checked; commit(); });
    li.querySelector(".delete").addEventListener("click", () => {
      state.tasks = state.tasks.filter((t) => t.id !== task.id);
      commit();
    });
    return li;
  }));
}

function renderNotes() {
  const list = $("note-list");
  const tpl = $("note-tpl");
  const sorted = [...state.notes].sort((a, b) => b.created - a.created);
  if (!sorted.length) return list.replaceChildren(emptyItem("Notes you write are kept between sessions."));

  list.replaceChildren(...sorted.map((note) => {
    const li = tpl.content.firstElementChild.cloneNode(true);
    li.querySelector(".text").textContent = note.text;
    const time = li.querySelector("time");
    const created = new Date(note.created);
    time.dateTime = created.toISOString();
    time.textContent = created.toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
    li.querySelector(".delete").addEventListener("click", () => {
      state.notes = state.notes.filter((n) => n.id !== note.id);
      commit();
    });
    return li;
  }));
}

// Renaming lives in Settings: a native prompt() would open a browser-style
// dialog that the widget's rounded shape cuts off.
function askName() {
  if (currentView !== "settings") toggleView("settings");
  const input = $("name-input");
  input.value = state.name;
  input.focus();
  input.select();
}

function saveName(e) {
  e.preventDefault();
  const next = $("name-input").value.trim().slice(0, 40);
  if (!next || next === state.name) return;
  state.name = next;
  commit();
}

function render() {
  renderHeader();
  renderStats();
  renderChart();
  renderTasks();
  renderNotes();
  renderRail();
  renderCalendar();
  renderSearch();
  renderAi();
  renderAvatar();
  renderCalendarSettings();
  renderWeather();
}

const timer = { length: 25 * 60, left: 25 * 60, handle: null, unlogged: 0 };

function renderTimer() {
  const m = Math.floor(timer.left / 60);
  const s = timer.left % 60;
  $("timer").textContent = `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  $("dial-progress").style.strokeDashoffset = DIAL_LENGTH * (timer.left / timer.length);
  $("timer-toggle").textContent = timer.handle ? "Pause" : timer.left < timer.length ? "Resume" : "Start";
  document.title = timer.handle ? `${$("timer").textContent} · Glass` : "Glass";
}

function logFocusMinute() {
  const key = dayKey();
  state.focus[key] = (state.focus[key] || 0) + 1;
  commit();
}

function tick() {
  timer.left -= 1;
  timer.unlogged += 1;
  if (timer.unlogged >= 60) {
    timer.unlogged = 0;
    logFocusMinute();
  }
  if (timer.left <= 0) {
    stopTimer();
    timer.left = timer.length;
    timer.unlogged = 0;
  }
  renderTimer();
}

function stopTimer() {
  clearInterval(timer.handle);
  timer.handle = null;
}

function setLength(minutes) {
  stopTimer();
  timer.length = timer.left = minutes * 60;
  timer.unlogged = 0;
  renderTimer();
}

function bindEvents() {
  $("task-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const input = $("task-input");
    const title = input.value.trim();
    if (!title) return;
    state.tasks.push({ id: newId(), title, done: false, created: Date.now() });
    input.value = "";
    commit();
  });

  const saveNote = () => {
    const input = $("note-input");
    const text = input.value.trim();
    if (!text) return;
    state.notes.push({ id: newId(), text, created: Date.now() });
    input.value = "";
    commit();
  };
  $("note-form").addEventListener("submit", (e) => {
    e.preventDefault();
    saveNote();
  });
  $("note-input").addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    saveNote();
  });

  $("name").addEventListener("click", askName);
  $("avatar").addEventListener("click", askName);
  $("name-form").addEventListener("submit", saveName);

  $("timer-toggle").addEventListener("click", () => {
    if (timer.handle) stopTimer();
    else timer.handle = setInterval(tick, 1000);
    renderTimer();
  });
  $("timer-reset").addEventListener("click", () => setLength(timer.length / 60));

  document.querySelectorAll(".presets button").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".presets button").forEach((b) => b.classList.toggle("selected", b === btn));
      setLength(Number(btn.dataset.min));
    });
  });

  bindShell();
  bindSections();
}

bindEvents();
renderTimer();
load()
  .then(render)
  .catch((err) => {
    console.error(err);
    setSaveState("Could not load saved data", true);
    render();
  })
  .finally(() => {
    loadEvents();
    loadRecent();
  });
