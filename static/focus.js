"use strict";

// Focus mode: a focus timer with breaks. Starting it opens a focus screen and
// hides the other sections until you stop; with the panel folded, the sidebar
// shows the minutes left. Each full minute of focus is logged to state.focus.

const SHORT_BREAK_MIN = 5;
const LONG_BREAK_MIN = 15;
const SESSIONS_PER_ROUND = 4;
const RAIL_RING_LENGTH = 2 * Math.PI * 20;

// endsAt is set while running: the clock is read from it, so a throttled or
// late timer tick never loses time.
const timer = {
  phase: "focus",
  focusMinutes: 25,
  length: 25 * 60,
  left: 25 * 60,
  endsAt: null,
  handle: null,
  logged: 0,
  sessions: 0,
  active: false,
  taskId: null,
};

let audio = null;

function secondsLeft() {
  return timer.endsAt ? Math.max(0, Math.ceil((timer.endsAt - Date.now()) / 1000)) : timer.left;
}

function clock(seconds) {
  return `${String(Math.floor(seconds / 60)).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}`;
}

function setPhase(phase, minutes) {
  timer.phase = phase;
  timer.length = timer.left = minutes * 60;
  timer.endsAt = null;
  timer.logged = 0;
}

function startTimer() {
  if (timer.handle) return;
  // Audio may only start after a click, and this always runs from one.
  audio = audio || new AudioContext();
  if (audio.state === "suspended") audio.resume();
  timer.endsAt = Date.now() + timer.left * 1000;
  timer.handle = setInterval(tick, 1000);
  renderTimer();
}

function pauseTimer() {
  timer.left = secondsLeft();
  timer.endsAt = null;
  clearInterval(timer.handle);
  timer.handle = null;
  renderTimer();
}

function logFocusMinute() {
  const key = dayKey();
  state.focus[key] = (state.focus[key] || 0) + 1;
  commit();
}

function tick() {
  timer.left = secondsLeft();
  if (timer.phase === "focus") {
    const elapsed = timer.length - timer.left;
    while (timer.logged + 60 <= elapsed) {
      timer.logged += 60;
      logFocusMinute();
    }
  }
  if (timer.left <= 0) finishPhase();
  else renderTimer();
}

// Two soft notes, rising after focus (time for a break) and falling after a break.
function chime(rising) {
  if (!audio) return;
  const notes = rising ? [660, 880] : [880, 660];
  notes.forEach((freq, i) => {
    const osc = audio.createOscillator();
    const gain = audio.createGain();
    const at = audio.currentTime + i * 0.28;
    osc.type = "sine";
    osc.frequency.value = freq;
    gain.gain.setValueAtTime(0.0001, at);
    gain.gain.exponentialRampToValueAtTime(0.25, at + 0.02);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.9);
    osc.connect(gain).connect(audio.destination);
    osc.start(at);
    osc.stop(at + 1);
  });
}

function finishPhase() {
  clearInterval(timer.handle);
  timer.handle = null;
  const wasFocus = timer.phase === "focus";
  chime(wasFocus);
  if (wasFocus) {
    timer.sessions += 1;
    const long = timer.sessions % SESSIONS_PER_ROUND === 0;
    setPhase("break", long ? LONG_BREAK_MIN : SHORT_BREAK_MIN);
    startTimer();
  } else {
    setPhase("focus", timer.focusMinutes);
    renderTimer();
  }
  if (currentView !== "focus") toggleView("focus");
}

function enterFocus() {
  timer.active = true;
  document.body.classList.add("focus-mode");
  if (currentView !== "focus") toggleView("focus");
  startTimer();
}

function stopFocus() {
  pauseTimer();
  setPhase("focus", timer.focusMinutes);
  timer.sessions = 0;
  timer.active = false;
  document.body.classList.remove("focus-mode");
  if (currentView === "focus") toggleView("home");
  renderTimer();
}

function setFocusLength(minutes) {
  timer.focusMinutes = minutes;
  if (!timer.active) {
    pauseTimer();
    setPhase("focus", minutes);
  }
  renderTimer();
}

function focusTask() {
  return state.tasks.find((t) => t.id === timer.taskId && !t.done) || null;
}

function renderFocusTasks() {
  const select = $("focus-task");
  if (!focusTask()) timer.taskId = null;
  const none = new Option("Nothing in particular", "");
  const open = state.tasks.filter((t) => !t.done).map((t) => new Option(t.title, t.id));
  select.replaceChildren(none, ...open);
  select.value = timer.taskId || "";
  $("focus-done").disabled = !timer.taskId;
}

function renderTimer() {
  const left = secondsLeft();
  const running = Boolean(timer.handle);
  const fraction = left / timer.length;
  const onBreak = timer.phase === "break";

  $("timer").textContent = clock(left);
  $("dial-progress").style.strokeDashoffset = DIAL_LENGTH * fraction;
  $("timer-toggle").textContent = timer.active ? "Open" : "Focus";
  document.querySelectorAll(".presets button").forEach((b) => {
    b.classList.toggle("selected", Number(b.dataset.min) === timer.focusMinutes);
    b.disabled = timer.active;
  });

  $("focus-time").textContent = clock(left);
  $("focus-progress").style.strokeDashoffset = DIAL_LENGTH * fraction;
  const session = (timer.sessions % SESSIONS_PER_ROUND) + 1;
  $("focus-phase").textContent = onBreak
    ? `${timer.length / 60 === LONG_BREAK_MIN ? "Long break" : "Break"} · stretch, look away from the screen`
    : `Focus · session ${session} of ${SESSIONS_PER_ROUND}`;
  $("focus-toggle").textContent = running ? "Pause" : left < timer.length ? "Resume" : onBreak ? "Start break" : "Start session";
  $("focus-skip").hidden = !onBreak;
  document.body.classList.toggle("on-break", onBreak);

  // Minutes left, or seconds in the last minute.
  $("rail-timer-text").textContent = left >= 60 ? String(Math.ceil(left / 60)) : `${left}s`;
  $("rail-progress").style.strokeDashoffset = RAIL_RING_LENGTH * fraction;
  $("rail-timer").title = `${onBreak ? "Break" : "Focus"}: ${clock(left)} left`;
  if (running) motion.timerTick(fraction);
  document.title = running ? `${clock(left)} · Glass` : "Glass";
}

function bindFocus() {
  $("timer-toggle").addEventListener("click", () => (timer.active ? toggleView("focus") : enterFocus()));
  $("timer-reset").addEventListener("click", () => setFocusLength(timer.focusMinutes));
  document.querySelectorAll(".presets button").forEach((btn) => {
    btn.addEventListener("click", () => setFocusLength(Number(btn.dataset.min)));
  });
  $("focus-toggle").addEventListener("click", () => (timer.handle ? pauseTimer() : startTimer()));
  $("focus-stop").addEventListener("click", stopFocus);
  $("focus-skip").addEventListener("click", () => {
    pauseTimer();
    setPhase("focus", timer.focusMinutes);
    renderTimer();
  });
  $("focus-task").addEventListener("change", (e) => {
    timer.taskId = e.target.value || null;
    $("focus-done").disabled = !timer.taskId;
  });
  $("focus-done").addEventListener("click", () => {
    const task = focusTask();
    if (!task) return;
    task.done = true;
    timer.taskId = null;
    commit();
  });
  $("focus-dnd").addEventListener("click", () => sendShell("settings:notifications"));
}
