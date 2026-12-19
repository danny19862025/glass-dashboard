"use strict";

// Music: shows what Windows' media session is playing (Spotify, a browser tab,
// Media Player) and sends play/pause, next, previous, seeking and the system
// volume through the shell.

const MUSIC_POLL_MS = 2000;
const MUSIC_TICK_MS = 500;
const VOLUME_SEND_MS = 80;
const MUSIC_ICONS = { play: "M8 5v14l11-7z", pause: "M7 5h4v14H7zM13 5h4v14h-4z" };
// receivedAt: when the page got the session, used if Windows gives no update time.
const music = { session: null, volume: null, message: "", receivedAt: 0, seeking: false, volumeHeldUntil: 0 };
let musicTimer = null;
let volumeSendTimer = null;

async function loadMusic() {
  clearTimeout(musicTimer);
  try {
    const res = await fetch("/api/media");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const view = await res.json();
    Object.assign(music, { session: view.session || null, volume: view.volume || null, message: view.message || "", receivedAt: Date.now() });
  } catch (err) {
    console.error("could not read what is playing", err);
  }
  renderMusic();
  // Quick while the Music section is open; the sidebar only needs to know whether something plays.
  musicTimer = setTimeout(loadMusic, currentView === "music" ? MUSIC_POLL_MS : MUSIC_POLL_MS * 3);
}

function clockTime(ms) {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

// Windows reports where the track was at one moment; count on from there while it plays.
function trackPosition(s) {
  const since = s.updated_ms > 0 ? s.updated_ms : music.receivedAt;
  const position = s.position_ms + (s.playing ? Date.now() - since : 0);
  return Math.min(Math.max(position, 0), s.duration_ms || position);
}

function renderTime() {
  const s = music.session;
  if (!s || s.duration_ms <= 0) return;
  const position = music.seeking ? Number($("music-seek").value) : trackPosition(s);
  if (!music.seeking) $("music-seek").value = String(position);
  $("music-elapsed").textContent = clockTime(position);
  followLyrics(position);
}

function renderVolume() {
  const v = music.volume;
  $("music-volume-row").hidden = !v;
  if (!v || Date.now() < music.volumeHeldUntil) return;
  const level = v.muted ? 0 : v.level;
  $("music-volume").value = String(level);
  $("music-volume-value").textContent = `${level}%`;
}

function renderMusic() {
  const s = music.session;
  const rail = document.querySelector('.rail-btn[data-view="music"]');
  rail.classList.toggle("playing", Boolean(s && s.playing));
  rail.title = s && s.title ? `${s.playing ? "Playing" : "Paused"}: ${s.title}` : "Music";
  $("music-empty").textContent = music.message || "Nothing is playing. Start music in Spotify, YouTube or another player and it shows up here.";
  $("music-empty").hidden = Boolean(s);
  $("music-now").hidden = !s;
  renderVolume();
  if (!s) return renderLyrics();
  $("music-app").textContent = s.app || "Media";
  $("music-title").textContent = s.title || "Unknown title";
  $("music-artist").textContent = s.artist;
  $("music-artist").hidden = !s.artist;
  $("music-toggle").querySelector("path").setAttribute("d", s.playing ? MUSIC_ICONS.pause : MUSIC_ICONS.play);
  $("music-toggle").setAttribute("aria-label", s.playing ? "Pause" : "Play");
  $("music-toggle").title = s.playing ? "Pause" : "Play";
  $("music-toggle").disabled = !s.can_toggle;
  $("music-next").disabled = !s.can_next;
  $("music-prev").disabled = !s.can_previous;
  $("music-time").hidden = s.duration_ms <= 0;
  $("music-seek").max = String(Math.max(s.duration_ms, 1));
  $("music-seek").disabled = !s.can_seek;
  $("music-length").textContent = clockTime(s.duration_ms);
  renderTime();
  if (lyrics.open) loadLyrics(s);
}

function musicCommand(name) {
  sendShell(`media:${name}`);
  clearTimeout(musicTimer);
  musicTimer = setTimeout(loadMusic, 400);
}

function bindSeek() {
  const seek = $("music-seek");
  seek.addEventListener("input", () => {
    music.seeking = true;
    renderTime();
  });
  seek.addEventListener("change", () => {
    const ms = Number(seek.value);
    music.seeking = false;
    if (music.session) Object.assign(music.session, { position_ms: ms, updated_ms: Date.now() });
    musicCommand(`seek:${Math.round(ms)}`);
  });
}

// Sends the volume as the slider moves, at most every 80 ms, and keeps the
// slider where the user put it until Windows has caught up.
function bindVolume() {
  const slider = $("music-volume");
  const send = () => {
    volumeSendTimer = null;
    sendShell(`media:volume:${slider.value}`);
  };
  slider.addEventListener("input", () => {
    music.volumeHeldUntil = Date.now() + 1500;
    $("music-volume-value").textContent = `${slider.value}%`;
    if (!volumeSendTimer) volumeSendTimer = setTimeout(send, VOLUME_SEND_MS);
  });
  slider.addEventListener("change", () => {
    clearTimeout(volumeSendTimer);
    send();
  });
}

function bindMusic() {
  $("music-toggle").addEventListener("click", () => musicCommand("toggle"));
  $("music-next").addEventListener("click", () => musicCommand("next"));
  $("music-prev").addEventListener("click", () => musicCommand("previous"));
  bindSeek();
  bindVolume();
  bindLyrics();
  document.querySelector('.rail-btn[data-view="music"]').addEventListener("click", () => {
    clearTimeout(musicTimer);
    musicTimer = setTimeout(loadMusic, 50);
  });
  setInterval(() => {
    if (currentView === "music") renderTime();
  }, MUSIC_TICK_MS);
  loadMusic();
}
