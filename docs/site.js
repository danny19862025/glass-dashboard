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
  next.src = `screenshots/${tab.dataset.shot}.jpg`;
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

// Scroll position drives two effects: the hero drawing back over the first
// screen, and the statement filling in while it crosses the middle of the view.
function followScroll() {
  const hero = document.querySelector(".hero");
  const statement = document.getElementById("statement");
  const words = splitStatement(statement);
  let queued = false;
  const update = () => {
    queued = false;
    const vh = window.innerHeight;
    hero.style.setProperty("--hero-p", Math.min(Math.max(window.scrollY / vh, 0), 1).toFixed(3));
    const box = statement.getBoundingClientRect();
    const progress = Math.min(Math.max((vh * 0.85 - box.top) / (vh * 0.5 + box.height * 0.5), 0), 1);
    const lit = Math.round(progress * words.length);
    words.forEach((word, i) => word.classList.toggle("lit", i < lit));
  };
  const queue = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(update);
  };
  window.addEventListener("scroll", queue, { passive: true });
  window.addEventListener("resize", queue);
  update();
}

revealOnScroll();
if (!reduceMotion.matches) followScroll();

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
