"use strict";

// The Animated look: slides the panel in and out, keeps the old section on
// screen while the new one covers it, and draws sparks. With the Standard look
// every call here does nothing beyond finishing at once.

const FOLD_MS = 240; // length of panel-away in motion.css
const LEAVE_MS = 220; // length of view-leave in motion.css
const ARRIVE_MS = 2000; // outlasts the bars and the ring lap
const PANEL_LEAD_MS = 260; // contents wait until the panel is most of the way out
const REST_AFTER_MS = 8000; // nothing moves once the pointer has been gone this long
const MAX_SPARKS = 90;
const SPARK_SPACING_PX = 16;
const SPARK_COLOURS = ["#ffffff", "#b9f1f5", "#f6c3dd"];

const motion = (() => {
  const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
  const canvas = document.createElement("canvas");
  canvas.className = "sparks";
  canvas.setAttribute("aria-hidden", "true");
  const ctx = canvas.getContext("2d");

  let chosen = false;
  let foldTimer = null;
  let restTimer = null;
  let leaving = null;
  let sparks = [];
  let frame = null;
  let lastFrame = 0;
  let lastPoint = null;

  const active = () => document.body.classList.contains("animated");

  function rim() {
    const frameEl = document.createElement("span");
    frameEl.className = "rim";
    frameEl.setAttribute("aria-hidden", "true");
    frameEl.append(document.createElement("i"));
    return frameEl;
  }

  function apply() {
    const on = chosen && !calm.matches;
    if (on === active()) return;
    document.body.classList.toggle("animated", on);
    if (on) {
      document.querySelector(".rail").append(rim());
      document.querySelector(".content").append(rim());
      document.body.append(canvas);
      fitCanvas();
      wake();
    } else {
      document.querySelectorAll(".rim").forEach((el) => el.remove());
      canvas.remove();
      sparks = [];
    }
  }

  function choose(animated) {
    chosen = animated;
    apply();
  }

  function wake() {
    document.body.classList.add("awake");
    clearTimeout(restTimer);
    restTimer = setTimeout(() => document.body.classList.remove("awake"), REST_AFTER_MS);
  }

  function fold(done) {
    cancelFold();
    if (!active() || !document.body.classList.contains("open")) {
      done();
      return;
    }
    document.body.classList.add("folding");
    foldTimer = setTimeout(() => {
      cancelFold();
      done();
    }, FOLD_MS);
  }

  function cancelFold() {
    clearTimeout(foldTimer);
    document.body.classList.remove("folding");
  }

  function finishLeaving() {
    if (!leaving) return;
    clearTimeout(leaving.timer);
    leaving.view.classList.remove("leaving");
    leaving.view.style.top = leaving.view.style.height = "";
    leaving.view.inert = false;
    leaving.view.hidden = leaving.view.id !== `view-${currentView}`;
    leaving = null;
  }

  // Called once the section called name is showing; last is the one it
  // replaced, or null when the panel was closed.
  function arrive(name, last) {
    finishLeaving();
    if (!active()) return;
    wake();
    const view = $(`view-${name}`);
    view.style.setProperty("--lead", `${last ? 60 : PANEL_LEAD_MS}ms`);
    view.classList.add("arriving");
    view.classList.toggle("over", Boolean(last));
    clearTimeout(view.arriveTimer);
    view.arriveTimer = setTimeout(() => view.classList.remove("arriving", "over"), ARRIVE_MS);
    if (last) leave($(`view-${last}`), view);
  }

  function leave(view, next) {
    view.classList.remove("arriving", "over");
    view.style.top = `${next.offsetTop}px`;
    view.style.height = `${next.offsetHeight}px`;
    view.classList.add("leaving");
    view.inert = true;
    view.hidden = false;
    leaving = { view, timer: setTimeout(finishLeaving, LEAVE_MS) };
  }

  function fitCanvas() {
    const scale = window.devicePixelRatio;
    canvas.width = Math.round(window.innerWidth * scale);
    canvas.height = Math.round(window.innerHeight * scale);
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
  }

  function addSpark(x, y, vx, vy) {
    if (sparks.length >= MAX_SPARKS) sparks.shift();
    const life = 600 + Math.random() * 600;
    const colour = SPARK_COLOURS[Math.floor(Math.random() * SPARK_COLOURS.length)];
    sparks.push({ x, y, vx, vy, life, age: 0, size: 0.7 + Math.random() * 1.3, colour });
    if (frame === null) {
      lastFrame = performance.now();
      frame = requestAnimationFrame(draw);
    }
  }

  // Runs only while there are sparks to draw.
  function draw(now) {
    const step = Math.min(now - lastFrame, 50);
    lastFrame = now;
    ctx.clearRect(0, 0, window.innerWidth, window.innerHeight);
    sparks = sparks.filter((s) => (s.age += step) < s.life);
    for (const s of sparks) {
      s.x += (s.vx * step) / 1000;
      s.y += (s.vy * step) / 1000;
      const left = 1 - s.age / s.life;
      ctx.fillStyle = s.colour;
      ctx.globalAlpha = left * 0.22;
      ctx.beginPath();
      ctx.arc(s.x, s.y, s.size * 3, 0, 2 * Math.PI);
      ctx.fill();
      ctx.globalAlpha = left;
      ctx.beginPath();
      ctx.arc(s.x, s.y, s.size, 0, 2 * Math.PI);
      ctx.fill();
    }
    frame = sparks.length ? requestAnimationFrame(draw) : null;
  }

  function trail(e) {
    if (!active()) return;
    wake();
    const point = { x: e.clientX, y: e.clientY };
    if (lastPoint && Math.hypot(point.x - lastPoint.x, point.y - lastPoint.y) < SPARK_SPACING_PX) return;
    lastPoint = point;
    const spread = () => (Math.random() - 0.5) * 14;
    for (let i = 0; i < 2; i += 1) addSpark(point.x + spread(), point.y + spread(), spread(), 8 + Math.random() * 16);
  }

  // Called each second the focus timer runs: sparks fly off the end of the ring.
  function timerTick(left) {
    if (!active() || !document.body.classList.contains("awake")) return;
    const dial = document.querySelector(".view:not([hidden]):not(.leaving) .dial");
    if (!dial) return;
    const box = dial.getBoundingClientRect();
    const angle = 2 * Math.PI * (1 - left) - Math.PI / 2;
    const radius = (box.width * 52) / 120; // the ring's radius in its 120-wide drawing
    const x = box.left + box.width / 2 + radius * Math.cos(angle);
    const y = box.top + box.height / 2 + radius * Math.sin(angle);
    for (let i = 0; i < 8; i += 1) {
      const away = angle + (Math.random() - 0.3) * 2;
      const speed = 10 + Math.random() * 30;
      addSpark(x, y, Math.cos(away) * speed, Math.sin(away) * speed);
    }
  }

  calm.addEventListener("change", apply);
  window.addEventListener("resize", () => { if (active()) fitCanvas(); });
  document.addEventListener("pointermove", trail);
  document.documentElement.addEventListener("pointerleave", () => { lastPoint = null; });

  return { choose, fold, cancelFold, arrive, timerTick, calm };
})();

function bindMotion(shell) {
  const buttons = document.querySelectorAll("#motion-toggle button");
  const show = (animated) => {
    buttons.forEach((b) => b.setAttribute("aria-pressed", String((b.dataset.motion === "animated") === animated)));
    motion.choose(animated);
  };
  show(Boolean(shell.animated));
  buttons.forEach((b) => b.addEventListener("click", () => {
    show(b.dataset.motion === "animated");
    sendShell(`motion:${b.dataset.motion}`);
  }));

  const showCalm = () => { $("motion-calm").hidden = !motion.calm.matches; };
  showCalm();
  motion.calm.addEventListener("change", showCalm);
}
