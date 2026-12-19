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
