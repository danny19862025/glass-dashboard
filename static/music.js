"use strict";

// Music: shows what Windows' media session is playing (Spotify, a browser tab,
// Media Player) and sends play/pause, next and previous through the shell.

const MUSIC_POLL_MS = 2000;
const MUSIC_ICONS = { play: "M8 5v14l11-7z", pause: "M7 5h4v14H7zM13 5h4v14h-4z" };
const music = { session: null, message: "" };
let musicTimer = null;

async function loadMusic() {
  clearTimeout(musicTimer);
  try {
    const res = await fetch("/api/media");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const view = await res.json();
    music.session = view.session || null;
    music.message = view.message || "";
  } catch (err) {
    console.error("could not read what is playing", err);
  }
  renderMusic();
  // Quick while the Music section is open; the sidebar only needs to know whether something plays.
  musicTimer = setTimeout(loadMusic, currentView === "music" ? MUSIC_POLL_MS : MUSIC_POLL_MS * 3);
}

function renderMusic() {
  const s = music.session;
  const rail = document.querySelector('.rail-btn[data-view="music"]');
  rail.classList.toggle("playing", Boolean(s && s.playing));
  rail.title = s && s.title ? `${s.playing ? "Playing" : "Paused"}: ${s.title}` : "Music";
  $("music-empty").textContent = music.message || "Nothing is playing. Start music in Spotify, YouTube or another player and it shows up here.";
  $("music-empty").hidden = Boolean(s);
  $("music-now").hidden = !s;
  if (!s) return;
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
}

function musicCommand(name) {
  sendShell(`media:${name}`);
  clearTimeout(musicTimer);
  musicTimer = setTimeout(loadMusic, 400);
}

function bindMusic() {
  $("music-toggle").addEventListener("click", () => musicCommand("toggle"));
  $("music-next").addEventListener("click", () => musicCommand("next"));
  $("music-prev").addEventListener("click", () => musicCommand("previous"));
  document.querySelector('.rail-btn[data-view="music"]').addEventListener("click", () => {
    clearTimeout(musicTimer);
    musicTimer = setTimeout(loadMusic, 50);
  });
  loadMusic();
}
