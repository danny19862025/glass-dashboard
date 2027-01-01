"use strict";

// The hero's tabs swap in screenshots of the real app, fading out and back in.
// Arrow keys move between tabs, as a tab list should.

const SWAP_MS = 260;
const shot = document.getElementById("shot");
const tabs = [...document.querySelectorAll(".tabs [role='tab']")];
const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

function show(tab) {
  if (tab.getAttribute("aria-selected") === "true") return;
  tabs.forEach((t) => {
    t.setAttribute("aria-selected", String(t === tab));
    t.tabIndex = t === tab ? 0 : -1;
  });
  const next = new Image();
  next.src = new URL(`${tab.dataset.shot}.jpg`, shot.src).href;
  const swap = () => {
    shot.src = next.src;
    shot.alt = tab.dataset.alt;
    shot.classList.remove("swapping");
  };
  if (reduceMotion.matches) return next.decode().then(swap, swap);
  shot.classList.add("swapping");
  Promise.all([next.decode(), new Promise((done) => setTimeout(done, SWAP_MS))]).then(swap, swap);
}

// Sections rise into place the first time they scroll into view.
function revealOnScroll() {
  const targets = document.querySelectorAll("[data-reveal]");
  if (reduceMotion.matches || !("IntersectionObserver" in window)) {
    targets.forEach((el) => el.classList.add("is-in"));
    return;
  }
  const observer = new IntersectionObserver((entries) => {
    entries.forEach((entry) => {
      if (!entry.isIntersecting) return;
      entry.target.classList.add("is-in");
      observer.unobserve(entry.target);
    });
  }, { rootMargin: "0px 0px -8% 0px", threshold: 0.12 });
  targets.forEach((el) => observer.observe(el));
}

// Wraps each word of the statement so it can light up as the reader reaches it.
function splitStatement(statement) {
  const words = statement.textContent.trim().split(/\s+/);
  statement.setAttribute("aria-label", statement.textContent.trim());
  statement.replaceChildren(...words.flatMap((word, i) => {
    const span = document.createElement("span");
    span.className = "word";
    span.setAttribute("aria-hidden", "true");
    span.textContent = word;
    return i < words.length - 1 ? [span, " "] : [span];
  }));
  return [...statement.querySelectorAll(".word")];
}

const clamp01 = (n) => Math.min(Math.max(n, 0), 1);
const LENS_ZOOM = 1.6;

// How far the pinned hero has zoomed out: 0 while the track's top is at the
// top of the view, 1 once the track has scrolled by its spare height. Where
// the hero isn't pinned (phones), the track has no spare height and this is 1.
function heroZoom(track, hero) {
  const run = track.offsetHeight - hero.offsetHeight;
  return run > 1 ? clamp01(-track.getBoundingClientRect().top / run) : 1;
}

// Places the lens with its centre at (x, y) in the statement's own
// coordinates, and shifts the enlarged copy so the same point sits under it.
function placeLens(lens, copy, x, y) {
  const r = lens.offsetWidth / 2;
  lens.style.transform = `translate(${x - r}px, ${y - r}px)`;
  copy.style.transform = `translate(${r - x * LENS_ZOOM}px, ${r - y * LENS_ZOOM}px) scale(${LENS_ZOOM})`;
}

// The lens sweeps across the lines and down as the statement scrolls past:
// three passes left to right on a smooth curve.
function lensPath(statement, lens, t) {
  const r = lens.offsetWidth / 2;
  const w = statement.offsetWidth;
  const h = statement.offsetHeight;
  return {
    x: r + (w - 2 * r) * (0.5 - 0.5 * Math.cos(t * Math.PI * 3)),
    y: r * 0.6 + (h - r * 1.2) * t,
  };
}

// Scroll position drives three effects: the hero zooming out of the sidebar,
// the statement filling in word by word, and the lens gliding over it.
function followScroll() {
  const track = document.querySelector(".hero-track");
  const hero = document.querySelector(".hero");
  const statement = document.getElementById("statement");
  const lens = document.getElementById("lens");
  const copy = lens.querySelector(".lens-copy");
  const words = splitStatement(statement);
  copy.innerHTML = statement.innerHTML;
  const copyWords = [...copy.querySelectorAll(".word")];
  lens.hidden = false;
  let pointer = null;
  let queued = false;
  const update = () => {
    queued = false;
    const vh = window.innerHeight;
    hero.style.setProperty("--z", heroZoom(track, hero).toFixed(4));
    const box = statement.getBoundingClientRect();
    const progress = clamp01((vh * 0.85 - box.top) / (vh * 0.5 + box.height * 0.5));
    const lit = Math.round(progress * words.length);
    words.forEach((word, i) => word.classList.toggle("lit", i < lit));
    copyWords.forEach((word, i) => word.classList.toggle("lit", i < lit));
    copy.style.width = `${statement.offsetWidth}px`;
    const at = pointer || lensPath(statement, lens, clamp01((vh - box.top) / (vh + box.height)));
    placeLens(lens, copy, at.x, at.y);
  };
  const wrap = statement.parentElement;
  wrap.addEventListener("pointermove", (e) => {
    const box = statement.getBoundingClientRect();
    pointer = { x: e.clientX - box.left, y: e.clientY - box.top };
    queue();
  });
  wrap.addEventListener("pointerleave", () => {
    pointer = null;
    queue();
  });
  const queue = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(update);
  };
  window.addEventListener("scroll", queue, { passive: true });
  window.addEventListener("resize", queue);
  update();
}

// The Animated clip plays only while it is on screen.
function playInView(clip) {
  new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) return clip.pause();
    // A browser may refuse to start it; the clip's own play button still works.
    clip.play().catch((err) => console.info("The clip did not start by itself:", err.message));
  }, { threshold: 0.4 }).observe(clip);
}

revealOnScroll();
if (!reduceMotion.matches) {
  followScroll();
  playInView(document.getElementById("motion-clip"));
}

tabs.forEach((tab, i) => {
  tab.tabIndex = i === 0 ? 0 : -1;
  tab.addEventListener("click", () => show(tab));
  tab.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const target = tabs[(i + step + tabs.length) % tabs.length];
    target.focus();
    show(target);
  });
});

// The Linux card shows the dependency command for the chosen distro.
const distroPick = document.getElementById("distro-pick");
if (distroPick) {
  const distroBtns = [...distroPick.querySelectorAll(".distro-tab")];
  distroBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      distroBtns.forEach((b) => {
        const active = b === btn;
        b.classList.toggle("active", active);
        b.setAttribute("aria-selected", String(active));
      });
      document.getElementById("deps-cmd").textContent = btn.dataset.command;
    });
  });
}

document.querySelectorAll(".copy-btn").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const target = document.getElementById(btn.dataset.copy);
    if (!target) return;
    try {
      await navigator.clipboard.writeText(target.textContent.trim());
      const prev = btn.textContent;
      btn.textContent = tr("Copied");
      setTimeout(() => { btn.textContent = prev; }, 1600);
    } catch {
      btn.textContent = tr("Select & copy");
    }
  });
});
