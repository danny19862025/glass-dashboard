"use strict";

// Weather from Open-Meteo (free, no account or key). The page asks it
// directly: the user picks cities by search, and only their positions are
// sent. The main city shows in the header and with a forecast; other cities
// show current weather in a list, and clicking one makes it the main city.

const WEATHER_REFRESH_MS = 30 * 60 * 1000;
const WEATHER_RETRY_MS = 5 * 60 * 1000;
const SVG_NS = "http://www.w3.org/2000/svg";
const MAX_CITIES = 5;

// WMO weather codes, as Open-Meteo reports them.
const CONDITIONS = [
  [[0], "Clear", "sun"],
  [[1], "Mostly clear", "partly"],
  [[2], "Partly cloudy", "partly"],
  [[3], "Overcast", "cloud"],
  [[45, 48], "Fog", "fog"],
  [[51, 53, 55, 56, 57], "Drizzle", "rain"],
  [[61, 63, 65, 66, 67, 80, 81, 82], "Rain", "rain"],
  [[71, 73, 75, 77, 85, 86], "Snow", "snow"],
  [[95, 96, 99], "Thunderstorm", "storm"],
];

const CLOUD = "M7 15h10a4 4 0 0 0 .5-7.97A6 6 0 0 0 6.1 8.1 3.5 3.5 0 0 0 7 15z";
const WEATHER_ICONS = {
  sun: "M12 7a5 5 0 1 0 0 10 5 5 0 1 0 0-10M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
  moon: "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z",
  partly: "M8 2.5V4M3.4 4.9l1 1M2 9.5h1.5M12.6 4.9l-1 1M5 12a3.5 3.5 0 0 1 6-4.4M9.5 21h8a3.5 3.5 0 0 0 .4-7A5 5 0 0 0 8.5 15a3 3 0 0 0 1 6z",
  cloud: "M7 19h10a4 4 0 0 0 .5-7.97A6 6 0 0 0 6.1 12.1 3.5 3.5 0 0 0 7 19z",
  fog: "M4 9h16M6 13h12M4 17h16M8 5h8",
  rain: `${CLOUD}M8 18l-1 3M12 18l-1 3M16 18l-1 3`,
  snow: `${CLOUD}M8 18.5h.01M12 18.5h.01M16 18.5h.01M10 21.5h.01M14 21.5h.01`,
  storm: `${CLOUD}M12.5 15l-2 3.5h3l-2 3.5`,
};

// attemptedFor: the place and unit last asked for, so each change fetches once
// and failures are retried by the timer rather than on every redraw.
const weather = { data: null, error: "", loadedFor: null, attemptedFor: null };
const cities = { data: [], error: "", loadedFor: null, attemptedFor: null };
let weatherTimer = null;

function condition(code) {
  const found = CONDITIONS.find(([codes]) => codes.includes(code));
  return found ? { text: found[1], icon: found[2] } : { text: "Unknown", icon: "cloud" };
}

function weatherIcon(name, extraClass = "") {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("class", `icon ${extraClass}`.trim());
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(SVG_NS, "path");
  path.setAttribute("d", WEATHER_ICONS[name]);
  svg.append(path);
  return svg;
}

function weatherKey() {
  const p = state.weather;
  return p ? `${p.latitude},${p.longitude},${state.weather_unit}` : null;
}

async function loadWeather() {
  clearTimeout(weatherTimer);
  const key = weatherKey();
  weather.attemptedFor = key;
  if (!key) {
    Object.assign(weather, { data: null, error: "", loadedFor: null });
    return renderWeather();
  }
  const place = state.weather;
  const params = new URLSearchParams({
    latitude: String(place.latitude),
    longitude: String(place.longitude),
    current: "temperature_2m,apparent_temperature,weather_code,is_day",
    daily: "weather_code,temperature_2m_max,temperature_2m_min",
    timezone: "auto",
    forecast_days: "5",
    temperature_unit: state.weather_unit === "f" ? "fahrenheit" : "celsius",
  });
  try {
    const res = await fetch(`https://api.open-meteo.com/v1/forecast?${params}`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    // The place or unit may have changed while this was loading.
    if (key === weatherKey()) Object.assign(weather, { data, error: "", loadedFor: key });
  } catch (err) {
    console.error("could not load the weather", err);
    weather.error = "Weather is unavailable right now. It will try again in a few minutes.";
  }
  renderWeather();
  weatherTimer = setTimeout(() => {
    loadWeather();
    loadCities();
  }, weather.error ? WEATHER_RETRY_MS : WEATHER_REFRESH_MS);
}

function citiesKey() {
  const list = state.weather_cities || [];
  return list.length ? `${list.map((p) => `${p.latitude},${p.longitude}`).join(";")}|${state.weather_unit}` : null;
}

// One request for every extra city: Open-Meteo takes comma-separated positions
// and answers with one result per position, in the same order.
async function loadCities() {
  const key = citiesKey();
  cities.attemptedFor = key;
  if (!key) {
    Object.assign(cities, { data: [], error: "", loadedFor: null });
    return renderCities();
  }
  const list = state.weather_cities;
  const params = new URLSearchParams({
    latitude: list.map((p) => p.latitude).join(","),
    longitude: list.map((p) => p.longitude).join(","),
    current: "temperature_2m,weather_code,is_day",
    daily: "temperature_2m_max,temperature_2m_min",
    timezone: "auto",
    forecast_days: "1",
    temperature_unit: state.weather_unit === "f" ? "fahrenheit" : "celsius",
  });
  try {
    const res = await fetch(`https://api.open-meteo.com/v1/forecast?${params}`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const body = await res.json();
    if (key === citiesKey()) Object.assign(cities, { data: Array.isArray(body) ? body : [body], error: "", loadedFor: key });
  } catch (err) {
    console.error("could not load weather for other cities", err);
    cities.error = "Weather for these cities is unavailable right now.";
  }
  renderCities();
}

function cityRow(place, data, index) {
  const li = document.createElement("li");
  li.className = "ai-row";
  const open = document.createElement("button");
  open.type = "button";
  open.className = "ai-item";
  open.title = `Make ${place.name} the main city`;
  const icon = document.createElement("span");
  icon.className = "city-icon";
  const text = document.createElement("span");
  text.className = "ai-text";
  const name = document.createElement("strong");
  name.textContent = place.name;
  const detail = document.createElement("span");
  const now = document.createElement("strong");
  now.className = "city-temp";
  if (data) {
    const sky = condition(data.current.weather_code);
    icon.append(weatherIcon(sky.icon === "sun" && !data.current.is_day ? "moon" : sky.icon));
    detail.textContent = `${sky.text} · ${temp(data.daily.temperature_2m_max[0])} / ${temp(data.daily.temperature_2m_min[0])}`;
    now.textContent = temp(data.current.temperature_2m);
  } else {
    detail.textContent = cities.error || "Loading…";
  }
  text.append(name, detail);
  open.append(icon, text, now);
  open.addEventListener("click", () => {
    const rest = [...state.weather_cities];
    rest[index] = state.weather;
    state.weather = place;
    state.weather_cities = rest;
    commit();
  });
  li.append(open, actionButton(`Remove ${place.name}`, "M6 6l12 12M18 6 6 18", () => {
    state.weather_cities = state.weather_cities.filter((_, i) => i !== index);
    commit();
  }));
  return li;
}

function renderCities() {
  const list = state.weather_cities || [];
  const data = cities.loadedFor === citiesKey() ? cities.data : [];
  $("weather-cities").replaceChildren(...list.map((place, i) => cityRow(place, data[i], i)));
  $("weather-cities-section").hidden = !list.length;
}

function temp(value) {
  return `${Math.round(value)}°`;
}

function forecastDay(daily, i) {
  const day = document.createElement("div");
  day.className = "forecast-day";
  const name = document.createElement("span");
  const [y, m, d] = daily.time[i].split("-").map(Number);
  name.textContent = i === 0 ? "Today" : new Date(y, m - 1, d).toLocaleDateString(undefined, { weekday: "short" });
  const range = document.createElement("span");
  range.className = "forecast-range";
  range.textContent = `${temp(daily.temperature_2m_max[i])} ${temp(daily.temperature_2m_min[i])}`;
  day.append(name, weatherIcon(condition(daily.weather_code[i]).icon), range);
  day.title = condition(daily.weather_code[i]).text;
  return day;
}

function weatherPrompt(text, withLink) {
  const p = document.createElement("p");
  p.className = "hint";
  p.textContent = text;
  if (withLink) {
    const link = document.createElement("button");
    link.type = "button";
    link.className = "link";
    link.textContent = "Add your city";
    link.addEventListener("click", openWeatherSettings);
    p.append(" ", link);
  }
  return p;
}

function renderWeatherCard() {
  const card = $("weather-card");
  if (!state.weather) return card.replaceChildren(weatherPrompt("See the weather here.", true));
  const data = weather.loadedFor === weatherKey() ? weather.data : null;
  if (!data) return card.replaceChildren(weatherPrompt(weather.error || "Loading weather…", false));

  const now = data.current;
  const sky = condition(now.weather_code);
  const icon = sky.icon === "sun" && !now.is_day ? "moon" : sky.icon;
  const head = document.createElement("div");
  head.className = "weather-now";
  const big = document.createElement("strong");
  big.textContent = `${temp(now.temperature_2m)}${state.weather_unit === "f" ? "F" : "C"}`;
  const text = document.createElement("div");
  text.className = "weather-text";
  const desc = document.createElement("span");
  desc.textContent = `${sky.text} · feels ${temp(now.apparent_temperature)}`;
  const where = document.createElement("span");
  where.textContent = state.weather.name;
  text.append(desc, where);
  head.append(weatherIcon(icon, "weather-icon"), big, text);

  const days = document.createElement("div");
  days.className = "forecast";
  days.append(...data.daily.time.map((_, i) => forecastDay(data.daily, i)));
  card.replaceChildren(head, days);
}

function renderWeather() {
  const data = weather.loadedFor === weatherKey() ? weather.data : null;
  const chip = $("weather-chip");
  chip.replaceChildren();
  if (state.weather && data) {
    const sky = condition(data.current.weather_code);
    chip.append(weatherIcon(sky.icon === "sun" && !data.current.is_day ? "moon" : sky.icon, "chip-icon"),
      `${temp(data.current.temperature_2m)} ${sky.text}`);
    chip.title = `${sky.text} in ${state.weather.name}`;
  }
  chip.hidden = !chip.childNodes.length;
  renderWeatherCard();

  $("weather-place").textContent = state.weather
    ? `Showing weather for ${[state.weather.name, state.weather.region].filter(Boolean).join(", ")}.`
    : "Search for your city to show the weather.";
  $("weather-remove").hidden = !state.weather;
  document.querySelectorAll("#weather-unit button").forEach((b) => {
    b.setAttribute("aria-pressed", String(b.dataset.unit === state.weather_unit));
  });
  $("weather-query").placeholder = state.weather ? "Add another city" : "Search for your city";
  renderCities();
  if (weatherKey() !== weather.attemptedFor) loadWeather();
  if (citiesKey() !== cities.attemptedFor) loadCities();
}

function samePlace(a, b) {
  return a && b && a.latitude === b.latitude && a.longitude === b.longitude;
}

// The first city picked becomes the main one; later picks join the list.
function pickPlace(place) {
  const list = state.weather_cities || [];
  if (!state.weather) state.weather = place;
  else if (samePlace(state.weather, place) || list.some((p) => samePlace(p, place))) return "That city is already added.";
  else if (list.length >= MAX_CITIES) return `You can add up to ${MAX_CITIES} more cities.`;
  else state.weather_cities = [...list, place];
  commit();
  return "";
}

function openWeatherSettings() {
  if (currentView !== "weather") toggleView("weather");
  $("weather-query").focus();
}

function showWeatherError(message) {
  $("weather-error").textContent = message;
  $("weather-error").hidden = !message;
}

function placeButton(result) {
  const li = document.createElement("li");
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "place";
  const name = document.createElement("strong");
  name.textContent = result.name;
  const region = [result.admin1, result.country].filter(Boolean).join(", ");
  const small = document.createElement("span");
  small.textContent = region;
  btn.append(name, small);
  btn.addEventListener("click", () => {
    const problem = pickPlace({
      name: String(result.name).slice(0, 100),
      region: region.slice(0, 120),
      latitude: result.latitude,
      longitude: result.longitude,
    });
    showWeatherError(problem);
    if (problem) return;
    $("weather-results").replaceChildren();
    $("weather-results").hidden = true;
    $("weather-query").value = "";
  });
  li.append(btn);
  return li;
}

async function searchPlaces(e) {
  e.preventDefault();
  const query = $("weather-query").value.trim();
  if (query.length < 2) return showWeatherError("Type at least two letters of your city's name.");
  const button = $("weather-form").querySelector("button");
  button.disabled = true;
  showWeatherError("");
  const params = new URLSearchParams({ name: query, count: "6", language: (navigator.language || "en").slice(0, 2), format: "json" });
  try {
    const res = await fetch(`https://geocoding-api.open-meteo.com/v1/search?${params}`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const results = (await res.json()).results || [];
    if (!results.length) showWeatherError(`No place called "${query}" was found. Try another spelling.`);
    $("weather-results").replaceChildren(...results.map(placeButton));
    $("weather-results").hidden = !results.length;
  } catch (err) {
    console.error("could not search for places", err);
    showWeatherError("Could not search right now. Check your internet connection.");
  }
  button.disabled = false;
}

function bindWeather() {
  $("weather-form").addEventListener("submit", searchPlaces);
  // Removing the main city promotes the next one, so the header keeps a city.
  $("weather-remove").addEventListener("click", () => {
    const [next, ...rest] = state.weather_cities || [];
    state.weather = next || null;
    state.weather_cities = rest;
    commit();
  });
  document.querySelectorAll("#weather-unit button").forEach((b) => {
    b.addEventListener("click", () => {
      state.weather_unit = b.dataset.unit;
      commit();
    });
  });
}
