"use strict";

// Lyrics from LRCLIB (free, no account or key), looked up only while the
// Lyrics panel is open, by the song's title and artist. Timed lyrics follow
// the song; otherwise the plain text is shown.

const LRCLIB_SEARCH = "https://lrclib.net/api/search";
// LRCLIB asks clients to name themselves; browsers forbid setting User-Agent.
const LYRICS_CLIENT = "Glass widget (https://github.com/danny19862025/glass-dashboard)";
const LYRICS_MESSAGES = {
  loading: "Looking for lyrics…",
  none: "No lyrics found for this song.",
  instrumental: "This track is instrumental.",
  busy: "The lyrics service is busy. Try again in a minute.",
  error: "Could not reach the lyrics service. Check your internet connection.",
};
// Video titles carry extras like "(Official Video)" that no lyrics record has.
const TITLE_NOISE = /\s*[([][^)\]]*(official|video|audio|lyric|visuali[sz]er|remaster|hd|4k|live)[^)\]]*[)\]]/gi;

const lyrics = { open: false, key: null, status: "idle", lines: [], plain: "", active: -1 };

// "Artist - Song" titles from YouTube put the real artist in the title, and
// the channel ("Artist - Topic", "ArtistVEVO") in the artist field.
function trackQuery(session) {
  let title = session.title.replace(TITLE_NOISE, "").split(" | ")[0].trim();
  let artist = session.artist.replace(/\s*-\s*Topic$|VEVO$/i, "").trim();
  const dash = title.indexOf(" - ");
  if (dash > 0) {
    artist = title.slice(0, dash).trim();
    title = title.slice(dash + 3).trim();
  }
  return { title, artist };
}

function parseLrc(text) {
  const lines = [];
  for (const raw of text.split("\n")) {
    const stamps = [...raw.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)];
    const words = raw.replace(/\[[^\]]*\]/g, "").trim();
    for (const [, min, sec] of stamps) lines.push({ time: (Number(min) * 60 + Number(sec)) * 1000, text: words });
  }
  return lines.sort((a, b) => a.time - b.time);
}

async function searchLyrics(params) {
  const res = await fetch(`${LRCLIB_SEARCH}?${new URLSearchParams(params)}`, { headers: { "Lrclib-Client": LYRICS_CLIENT } });
  if (res.status === 429 || res.status === 503) throw Object.assign(new Error("busy"), { busy: true });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

// Prefers a record of the same length as the track, then timed lyrics.
function bestRecord(records, durationMs) {
  const seconds = durationMs / 1000;
  const close = (r) => !seconds || Math.abs(r.duration - seconds) <= 3;
  return records.find((r) => close(r) && r.syncedLyrics)
    || records.find((r) => close(r) && r.plainLyrics)
    || records.find((r) => r.syncedLyrics || r.plainLyrics)
    || records.find((r) => r.instrumental);
}

async function loadLyrics(session) {
  const { title, artist } = trackQuery(session);
  const key = `${artist}|${title}`;
  if (!title || key === lyrics.key) return;
  Object.assign(lyrics, { key, status: "loading", lines: [], plain: "", active: -1 });
  renderLyrics();
  let status;
  let record;
  try {
    let records = artist ? await searchLyrics({ track_name: title, artist_name: artist }) : [];
    if (!records.length) records = await searchLyrics({ q: `${artist} ${title}`.trim() });
    record = bestRecord(records, session.duration_ms);
    status = !record ? "none" : record.instrumental && !record.plainLyrics ? "instrumental" : "ok";
  } catch (err) {
    console.error("could not load lyrics", err);
    status = err.busy ? "busy" : "error";
  }
  if (key !== lyrics.key) return;
  // A failed lookup is retried the next time this song is seen.
  if (status === "busy" || status === "error") lyrics.key = null;
  Object.assign(lyrics, {
    status,
    lines: status === "ok" && record.syncedLyrics ? parseLrc(record.syncedLyrics) : [],
    plain: status === "ok" ? record.plainLyrics || "" : "",
  });
  renderLyrics();
}

function renderLyrics() {
  $("lyrics-toggle").textContent = lyrics.open ? "Hide" : "Show";
  $("lyrics-toggle").setAttribute("aria-expanded", String(lyrics.open));
  $("lyrics-body").hidden = !lyrics.open;
  $("lyrics-note").hidden = !lyrics.open;
  if (!lyrics.open) return;
  const body = $("lyrics-body");
  if (lyrics.status !== "ok") {
    const p = document.createElement("p");
    p.className = "hint";
    p.textContent = music.session ? LYRICS_MESSAGES[lyrics.status] || "" : "Play a song to see its lyrics.";
    return body.replaceChildren(p);
  }
  if (!lyrics.lines.length) {
    const p = document.createElement("p");
    p.className = "lyrics-plain";
    p.textContent = lyrics.plain;
    return body.replaceChildren(p);
  }
  lyrics.active = -1;
  body.replaceChildren(...lyrics.lines.map((line) => {
    const p = document.createElement("p");
    p.className = "lyric-line";
    p.textContent = line.text || "…";
    return p;
  }));
}

// Called on every music tick with the track position.
function followLyrics(positionMs) {
  if (!lyrics.open || lyrics.status !== "ok" || !lyrics.lines.length) return;
  let index = -1;
  while (index + 1 < lyrics.lines.length && lyrics.lines[index + 1].time <= positionMs) index += 1;
  if (index === lyrics.active) return;
  const body = $("lyrics-body");
  body.children[lyrics.active]?.classList.remove("current");
  lyrics.active = index;
  const line = body.children[index];
  if (!line) return;
  line.classList.add("current");
  body.scrollTo({ top: line.offsetTop - body.clientHeight / 2 + line.offsetHeight / 2, behavior: "smooth" });
}

function bindLyrics() {
  $("lyrics-toggle").addEventListener("click", () => {
    lyrics.open = !lyrics.open;
    renderLyrics();
    if (lyrics.open && music.session) loadLyrics(music.session);
  });
}
