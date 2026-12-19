"use strict";

// Calendar, Search and profile picture. They read the shared `state` and helpers
// from app.js, which loads after this file and calls the render functions.

const calendar = { year: new Date().getFullYear(), month: new Date().getMonth(), selected: null };

function sameDay(ms, key) {
  return dayKey(new Date(ms)) === key;
}

function renderCalendar() {
  const first = new Date(calendar.year, calendar.month, 1);
  $("cal-title").textContent = first.toLocaleDateString(undefined, { month: "long", year: "numeric" });

  // Weeks start on Monday; the grid always shows six full weeks.
  const lead = (first.getDay() + 6) % 7;
  const start = new Date(calendar.year, calendar.month, 1 - lead);
  const today = dayKey();
  const selected = calendar.selected || today;

  $("cal-weekdays").replaceChildren(...Array.from({ length: 7 }, (_, i) => {
    const span = document.createElement("span");
    span.textContent = new Date(2024, 0, 1 + i).toLocaleDateString(undefined, { weekday: "narrow" });
    return span;
  }));

  $("cal-days").replaceChildren(...Array.from({ length: 42 }, (_, i) => {
    const date = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i);
    const key = dayKey(date);
    const btn = document.createElement("button");
    btn.className = "cal-day";
    btn.textContent = date.getDate();
    btn.classList.toggle("outside", date.getMonth() !== calendar.month);
    btn.classList.toggle("today", key === today);
    btn.classList.toggle("selected", key === selected);
    btn.classList.toggle("has-focus", (state.focus[key] || 0) > 0);
    const events = eventsOn(key);
    btn.classList.toggle("has-events", events.length > 0);
    if (events.length) btn.style.setProperty("--event", calendarColor(events[0].calendar));
    btn.setAttribute("aria-label", date.toLocaleDateString(undefined, { dateStyle: "full" }));
    btn.addEventListener("click", () => {
      calendar.selected = key;
      renderCalendar();
    });
    return btn;
  }));

  renderDayDetail(selected);
}

function renderDayDetail(key) {
  const [y, m, d] = key.split("-").map(Number);
  const title = document.createElement("strong");
  title.textContent = new Date(y, m - 1, d).toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });
  const minutes = state.focus[key] || 0;
  const added = state.tasks.filter((t) => sameDay(t.created, key)).length;
  const notes = state.notes.filter((n) => sameDay(n.created, key)).length;
  const summary = document.createElement("p");
  summary.textContent = [
    minutes ? `${minutes} min focus` : "No focus",
    `${added} task${added === 1 ? "" : "s"}`,
    `${notes} note${notes === 1 ? "" : "s"}`,
  ].join(" · ");
  $("day-detail").replaceChildren(title, eventList(key), summary);
}

function shiftMonth(delta) {
  const next = new Date(calendar.year, calendar.month + delta, 1);
  calendar.year = next.getFullYear();
  calendar.month = next.getMonth();
  renderCalendar();
}

function renderSearch() {
  const query = $("search-input").value.trim().toLowerCase();
  const list = $("search-results");
  if (!query) return list.replaceChildren(emptyItem("Type to search your tasks and notes."));

  const hits = [
    ...state.tasks.filter((t) => t.title.toLowerCase().includes(query)).map((t) => ["Task", t.title, "tasks"]),
    ...state.notes.filter((n) => n.text.toLowerCase().includes(query)).map((n) => ["Note", n.text, "notes"]),
  ];
  if (!hits.length) return list.replaceChildren(emptyItem(`Nothing matches "${query}".`));

  list.replaceChildren(...hits.slice(0, 50).map(([kind, text, view]) => {
    const li = document.createElement("li");
    li.className = "result";
    const label = document.createElement("small");
    label.textContent = kind;
    li.append(label, text.length > 140 ? `${text.slice(0, 140)}…` : text);
    li.addEventListener("click", () => toggleView(view));
    return li;
  }));
}

// Profile picture: resized in the page to a small square so the data file
// stays light; the shell refuses anything that is not a small image.
const AVATAR_SIZE = 160;
const MAX_UPLOAD_BYTES = 15 * 1024 * 1024;

function renderAvatar() {
  const initial = (state.name || "?").trim().charAt(0).toUpperCase() || "?";
  const color = state.avatar_color || "#8cc4ff";
  for (const [box, img, letter] of [["avatar", "avatar-img", "avatar-initial"], ["avatar-preview", "avatar-preview-img", "avatar-preview-initial"]]) {
    $(box).style.setProperty("--avatar", color);
    $(letter).textContent = initial;
    $(letter).hidden = Boolean(state.avatar_image);
    if (state.avatar_image) $(img).src = state.avatar_image;
    else $(img).removeAttribute("src");
    $(img).hidden = !state.avatar_image;
  }
  $("avatar-remove").disabled = !state.avatar_image;
  document.querySelectorAll(".swatch").forEach((s) => s.classList.toggle("selected", s.dataset.color === color));
}

function showAvatarError(message) {
  $("avatar-error").textContent = message;
  $("avatar-error").hidden = !message;
}

async function shrinkPicture(file) {
  const bitmap = await createImageBitmap(file);
  const side = Math.min(bitmap.width, bitmap.height);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = AVATAR_SIZE;
  // Centre-crop to a square, then scale down.
  canvas.getContext("2d").drawImage(
    bitmap, (bitmap.width - side) / 2, (bitmap.height - side) / 2, side, side, 0, 0, AVATAR_SIZE, AVATAR_SIZE,
  );
  bitmap.close();
  return canvas.toDataURL("image/jpeg", 0.85);
}

async function uploadPicture(e) {
  const file = e.target.files[0];
  e.target.value = "";
  if (!file) return;
  if (!file.type.startsWith("image/")) return showAvatarError("That file is not a picture.");
  if (file.size > MAX_UPLOAD_BYTES) return showAvatarError("That picture is too large (15 MB at most).");
  try {
    state.avatar_image = await shrinkPicture(file);
    showAvatarError("");
    commit();
  } catch (err) {
    console.error(err);
    showAvatarError("Could not read that picture. Try a PNG or JPEG.");
  }
}

function bindSections() {
  bindMessages();
  bindMail();
  bindMusic();
  bindCalendars();
  bindAi();
  bindWeather();
  $("avatar-file").addEventListener("change", uploadPicture);
  $("avatar-remove").addEventListener("click", () => {
    state.avatar_image = null;
    commit();
  });
  document.querySelectorAll(".swatch").forEach((swatch) => {
    swatch.addEventListener("click", () => {
      state.avatar_color = swatch.dataset.color;
      commit();
    });
  });
  $("cal-prev").addEventListener("click", () => shiftMonth(-1));
  $("cal-next").addEventListener("click", () => shiftMonth(1));
  $("search-input").addEventListener("input", renderSearch);
  $("search-form").addEventListener("submit", (e) => e.preventDefault());

}
