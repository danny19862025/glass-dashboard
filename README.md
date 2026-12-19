# Glass

A floating desktop widget written in Rust, styled as clear glass with rounded edges. It has a focus
timer, stats, a 7-day focus chart, tasks and notes. Everything you enter is saved to
`dashboard.json`, so it is still there after you close and reopen the widget.

## Run

```powershell
cargo run --release
```

- It starts as a slim glass sidebar. Click any section icon to open its panel,
  and click the same icon again (or press Esc) to fold it back into the sidebar.
- The panel opens toward the middle of the screen, so the sidebar can sit against
  either screen edge. Each section's blocks slide in one after another as it opens.
- Settings > Layout switches between the vertical sidebar and a horizontal bar for
  the top or bottom of the screen. The bar's panel opens below it, or above it when
  the bar is in the lower half. Switching keeps the widget where it was, moved just
  enough to stay clear of the screen edges and the taskbar, and is remembered.
- Drag the widget by the three lines at the top of the sidebar, or by the greeting.
- The gear opens Settings: profile picture, open at sign-in, calendars,
  your name, and a Glass tint slider (0% is fully transparent). Clicking your
  profile circle also opens it.
- The pin button floats the widget above other windows. When it's off, the widget
  sits on the desktop behind your other windows.
- The widget remembers where you left it, whether it was pinned, and its glass
  settings. These are saved in `widget.json`, next to the data file.
- The AI section opens Claude, Gemini or ChatGPT, keeps pinned chats and
  projects, and, if you turn it on, lists your recent chats from Chrome or Edge
  history. History is read from a temporary copy on this computer, only for those
  three sites, and nothing is sent anywhere.
- **Open when I sign in** (Settings) adds the widget to Windows' start-up list
  (`HKCU\...\CurrentVersion\Run`, value "Glass Dashboard"), passing the data file
  in use with `--data` so it opens with the same tasks and settings. Keep the
  `.exe` and data file somewhere permanent before turning it on.
- **Focus mode**: press Focus on Home. A focus screen shows a countdown ring and
  the task you're working on (Mark task done ticks it off), and the other sections
  hide until you press Stop. After each session a chime plays, the widget opens and
  a 5-minute break starts; every 4th break is 15 minutes. With the panel folded, the
  sidebar shows the time left. "Turn on Do not disturb" opens Windows' notification
  settings, since Windows has no supported way for apps to switch it.
- **Weather** (its own sidebar button) uses [Open-Meteo](https://open-meteo.com/), which needs no
  account or key. Search for your city; only that city's position is sent. The
  header shows the current weather, with a 5-day forecast in the section. Search
  again to add up to 5 more cities, listed with their current weather; click one
  to make it the main city.
- **Messages** (the paper-plane button) opens WhatsApp or Telegram (the desktop
  app if it's installed, the web version otherwise), Phone Link or Google
  Messages. Each saved contact also has a Telegram button. Save
  contacts with their country code, then type a quick message: it opens in
  WhatsApp, ready for you to press send. WhatsApp and the others don't let other
  apps read your chats, so the widget never shows or reads them. Contacts are
  kept in the data file only.
- **Recent messages** (Messages section, off until you turn it on) lists the
  latest WhatsApp, Telegram, Phone Link, Messenger, Signal and Discord messages
  from the notifications Windows keeps. They are read on this computer, every
  20 seconds, held in memory only and never saved. If Windows has notification
  access turned off, the section links to the setting.
- **Music** (the note button) shows what Windows' media controls are playing,
  such as Spotify, YouTube in a browser or Media Player, with previous,
  play/pause and next. The button turns blue while something plays. Below the
  buttons, a time bar shows where the track is and lets you jump to any point
  (when the player allows it), and a volume slider sets the Windows volume.
  **Lyrics** come from [LRCLIB](https://lrclib.net/) when you open that panel;
  only the song's title and artist are sent. Timed lyrics highlight the line
  being sung.
- **About Glass** (bottom of Settings) links to this repository and to
  Buy Me a Coffee. The Website button is greyed out until the site exists.

## Where data is saved

By default the data goes in `dashboard.json`, next to the built `.exe`. To use another file,
start the app with `--data <path>`, or set the `GLASS_DATA` environment variable
(`--data` wins if both are given).

Each save writes to a temp file first and then renames it over the real one, so a crash
in the middle of a save can't leave you with a half-written file.

## Connected calendars

Settings > Calendars connects up to 10 calendars by their iCal link; their
events then show in the Calendar section. The widget only reads them.

- **Google:** calendar.google.com > Settings > your calendar > "Secret address in iCal format".
- **Apple iCloud:** share the calendar in Calendar, turn on Public Calendar, copy the link.
  Anyone with that link can view the calendar.
- **Outlook:** Settings > Calendar > Shared calendars > Publish a calendar > ICS link.

Links are kept in `dashboard.json` and treated as secrets: errors never print
them. Calendars download on a background thread at launch, every 15 minutes
and when you press Refresh; events from 3 months back to 13 months ahead are
shown, with repeating events expanded. Downloaded events are kept in memory only.

`cargo test --release -- --ignored` also runs a test that downloads a public
Google holiday calendar.

## Build troubleshooting (Windows)

If linking fails with `LNK1104: cannot open file 'msvcrt.lib'`, your newest Visual Studio
is missing the C++ desktop libraries. You can either install the **Desktop development
with C++** workload, or build from a "x64 Native Tools Command Prompt for VS 2022".
