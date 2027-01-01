# Glass

A floating glass sidebar for Windows 10 and 11. It sits on your desktop, folds down
to a slim pill, and opens into a panel with your tasks, notes, focus timer,
calendar, weather, AI chats, messages, mail and music controls. Written in Rust;
everything you enter is saved on your own computer.

<p align="center">
  <img src="docs/screenshots/sidebar.jpg" alt="Glass folded into its sidebar" height="460">
  &nbsp;&nbsp;
  <img src="docs/screenshots/home.jpg" alt="Glass open on Home, with stats, focus timer and a 7-day chart" height="460">
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9nms9j2tm27t?ocid=webpdpshare"><strong>Microsoft Store</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/danny19862025/glass-dashboard/releases/latest"><strong>Download Glass.exe</strong></a>
  &nbsp;·&nbsp;
  <a href="#macos-test-install"><strong>macOS (test install)</strong></a>
  &nbsp;·&nbsp;
  <a href="#linux"><strong>Linux</strong></a>
  &nbsp;·&nbsp;
  <a href="https://danny19862025.github.io/glass-dashboard/"><img src="docs/icon.png" alt="" width="18" height="18" align="center"> Website</a>
</p>

<p align="center">
  <a href="https://buymeacoffee.com/danny1986"><img src="https://img.buymeacoffee.com/button-api/?text=Buy%20me%20a%20coffee&emoji=%E2%98%95&slug=danny1986&button_colour=FFDD00&font_colour=000000&font_family=Comic&outline_colour=000000&coffee_colour=ffffff" alt="Buy me a coffee" height="44"></a>
</p>

## Contents

- [Install](#install)
  - [Windows](#windows)
  - [macOS (test install)](#macos-test-install)
  - [Linux](#linux)
- [Using the widget](#using-the-widget)
- [Sections](#sections)
- [Settings](#settings)
- [Privacy](#privacy)
- [Where your data is saved](#where-your-data-is-saved)
- [Build from source](#build-from-source)
- [Microsoft Store package](#microsoft-store-package)
- [Troubleshooting](#troubleshooting)

## Install

### Windows

**Microsoft Store (recommended):** install Glass directly from the [Microsoft Store](https://apps.microsoft.com/detail/9nms9j2tm27t?ocid=webpdpshare) for automatic updates and no SmartScreen prompt.

**Standalone exe (9 MB, no installer):**

1. Download **Glass.exe** from the [latest release](https://github.com/danny19862025/glass-dashboard/releases/latest).
2. Make a folder for it that you will keep, such as `Documents\Glass`, and move
   `Glass.exe` into it. Glass saves your tasks and settings next to the exe, so
   don't run it straight from Downloads if you clear that folder.
3. Double-click **Glass.exe**.
   - The exe is not code-signed yet, so the first time Windows SmartScreen may say
     "Windows protected your PC". Click **More info**, then **Run anyway**.
4. The sidebar appears on the right of your screen. Drag it by the three lines at
   the top to wherever you like.
5. Optional: open **Settings** (the gear) and turn on **Open when I sign in**, so
   Glass starts with Windows.

Glass needs the **Microsoft Edge WebView2 Runtime**, which comes with Windows 11
and with up-to-date Windows 10. If Glass doesn't open, install the runtime from
[Microsoft's WebView2 page](https://developer.microsoft.com/microsoft-edge/webview2/)
(choose "Evergreen Bootstrapper").

**Updating:** close Glass (the × on the sidebar), replace `Glass.exe` with the new
one, and open it again. Your data stays in the same folder.

**Uninstalling:** turn off **Open when I sign in** in Settings, close Glass, and
delete its folder.

### macOS (test install)

An experimental macOS build is available on the
[`macos-test-install`](https://github.com/danny19862025/glass-dashboard/tree/macos-test-install)
branch. It compiles from source and packages `Glass.app` into `/Applications`
(or `~/Applications`).

**1. Prerequisites:** Xcode Command Line Tools (`xcode-select --install`) and
[Rust](https://rustup.rs/).

**2. Run the macOS test installer:**

```bash
curl -fsSL https://raw.githubusercontent.com/danny19862025/glass-dashboard/macos-test-install/packaging/install-macos.sh | bash
```

Or clone the branch and run the script locally:

```bash
git clone -b macos-test-install https://github.com/danny19862025/glass-dashboard.git
cd glass-dashboard
./packaging/install-macos.sh
```

Launch **Glass** from Spotlight or Applications. On macOS, your data is saved in
`~/Library/Application Support/Glass/`.

> **Note:** This is a macOS test build. Tasks, notes, focus timer, calendar,
> weather, AI shortcuts & recent chats (Chrome, Edge, Brave, Arc, Vivaldi),
> message links, IMAP mail (via macOS Keychain), music controls (Spotify & Apple
> Music + system volume), and LaunchAgent startup work on macOS. Only the
> Windows notification-history inbox is Windows-only.

**Uninstalling on macOS:**

```bash
./packaging/uninstall-macos.sh
```

### Linux

The Linux version is on the
[`linux-test-install`](https://github.com/danny19862025/glass-dashboard/tree/linux-test-install)
branch. It compiles from source and installs the binary (`~/.local/bin/glass-dashboard`),
app icon, and desktop launcher entry.

**1. Install build dependencies** (plus [Rust](https://rustup.rs/) if you don't have `cargo`):

<img src="https://cdn.simpleicons.org/debian/D70A53" width="16" height="16" alt="" valign="middle" /> **Debian / Ubuntu**

```bash
sudo apt install build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libssl-dev
```

<img src="https://cdn.simpleicons.org/fedora/51A2DA" width="16" height="16" alt="" valign="middle" /> **Fedora**

```bash
sudo dnf install gcc pkgconf-pkg-config gtk3-devel webkit2gtk4.1-devel openssl-devel
```

<img src="https://cdn.simpleicons.org/archlinux/1793D1" width="16" height="16" alt="" valign="middle" /> **Arch / CachyOS**

```bash
sudo pacman -S base-devel pkgconf gtk3 webkit2gtk-4.1 openssl
```

<img src="https://cdn.simpleicons.org/opensuse/73BA25" width="16" height="16" alt="" valign="middle" /> **openSUSE**

```bash
sudo zypper install gcc pkg-config gtk3-devel webkit2gtk3-devel libopenssl-devel
```

<img src="https://cdn.simpleicons.org/gentoo/9F92E8" width="16" height="16" alt="" valign="middle" /> **Gentoo**

```bash
sudo emerge --ask --noreplace virtual/pkgconfig x11-libs/gtk+:3 net-libs/webkit-gtk:4.1 dev-libs/openssl
```

**2. Run the Linux installer:**

```bash
curl -fsSL https://raw.githubusercontent.com/danny19862025/glass-dashboard/linux-test-install/packaging/install-linux.sh | bash
```

Or clone the branch and run the script locally:

```bash
git clone -b linux-test-install https://github.com/danny19862025/glass-dashboard.git
cd glass-dashboard
./packaging/install-linux.sh
```

Launch Glass from your application menu or run `glass-dashboard` in a terminal.
On Linux, your data is saved in `~/.local/share/glass/` (`dashboard.json` and `widget.json`).

> **Note:** Glass is fully tested on Linux, on both Wayland and X11. Tasks,
> notes, focus timer, calendar, weather, AI shortcuts & recent chats (Chrome,
> Chromium, Edge, Brave, Vivaldi), message links, IMAP mail (via Freedesktop
> Secret Service / `secret-tool` with a `0600` fallback), music controls
> (`playerctl` + PipeWire `wpctl` / PulseAudio `pactl`), and XDG autostart work
> on Linux. Only the Windows notification-history inbox is Windows-only.

**Uninstalling on Linux:**

```bash
./packaging/uninstall-linux.sh
```

## Using the widget

- **Open and fold:** click any icon on the sidebar to open that section. Click the
  same icon again, or press **Esc**, to fold it back.
- **Move:** drag the three lines at the top of the sidebar, or the greeting. Glass
  remembers where you left it.
- **Minimize:** click the arrow under the three lines to shrink Glass to just that
  button. Click it again to bring the sidebar back, or drag it to move Glass.
- **Either side of the screen:** the panel always opens toward the middle, so the
  sidebar can sit against the left or right edge.
- **Float on top:** the pin button keeps Glass above other windows. With it off,
  Glass sits on the desktop behind your windows.
- **Close:** the × at the bottom of the sidebar.

### Horizontal layout

Settings > Layout turns the sidebar into a bar for the top or bottom of the
screen. The panel opens below the bar, or above it when the bar is in the lower
half of the screen.

<p align="center"><img src="docs/screenshots/horizontal.jpg" alt="Glass as a horizontal bar with the Weather panel open below it" width="620"></p>

### Animated look

Settings > Animation has two choices. **Standard** is the quiet look. **Animated**
slides the panel out from the sidebar, runs light around its edge and trails
sparks behind the pointer. It rests about 8 seconds after the pointer stops
moving over Glass.

<p align="center"><img src="docs/screenshots/animated.jpg" alt="The Animated look with Home open: tinted glass, a lit edge and coloured chart bars" width="300"></p>

## Sections

### Home and focus timer

<img src="docs/screenshots/home.jpg" alt="Home section" align="right" width="260">

Home shows how many tasks are open and done, minutes focused today and this week,
and a chart of the last 7 days.

Pick 15, 25 or 50 minutes and press **Focus** to start focus mode:

- A focus screen shows the countdown and the task you're working on. **Mark task
  done** ticks it off.
- The other sections hide until you press **Stop**, so there's less to click on.
- When a session ends, a chime plays, the widget opens and a 5-minute break starts.
  Every 4th break is 15 minutes.
- With the panel folded, the sidebar shows the minutes left.
- "Turn on Do not disturb" opens Windows' notification settings. Windows doesn't
  let apps switch it on themselves.

<br clear="right">

<p align="center"><img src="docs/screenshots/focus.jpg" alt="Focus mode with a countdown ring" width="260"></p>

### Tasks and notes

<p>
  <img src="docs/screenshots/tasks.jpg" alt="Tasks section" width="260">
  &nbsp;
  <img src="docs/screenshots/notes.jpg" alt="Notes section" width="260">
</p>

Add tasks and tick them off; the red dot on the sidebar means some are still open.
Notes keep longer text, and **Ctrl+Enter** saves one. The search button finds
words in both.

### Calendar

<img src="docs/screenshots/calendar.jpg" alt="Calendar section" align="right" width="260">

A month view. Dots mark days with focus time or events, and clicking a day lists
its events, focus minutes, tasks and notes.

Connect up to 10 Google, Apple iCloud or Outlook calendars in **Settings >
Calendars** by pasting the calendar's iCal link:

- **Google:** calendar.google.com > Settings > your calendar > "Secret address in
  iCal format".
- **Apple iCloud:** share the calendar in Calendar, turn on Public Calendar, and
  copy the link. Anyone with that link can view the calendar.
- **Outlook:** Settings > Calendar > Shared calendars > Publish a calendar > ICS link.

Glass only reads these calendars. It downloads them when it starts, every 15
minutes and when you press Refresh, and shows events from 3 months back to 13
months ahead, with repeating events included.

<br clear="right">

### Weather

<img src="docs/screenshots/weather.jpg" alt="Weather section with a 5-day forecast and two more cities" align="right" width="260">

Search for your city to see the current weather and a 5-day forecast. The
greeting shows today's weather on every section.

- Search again to add up to 5 more cities, each with its current weather and
  today's high and low.
- Click a city to make it the main one.
- °C / °F switch.

Weather comes from [Open-Meteo](https://open-meteo.com/), which needs no account.
Only the position of the cities you pick is sent.

<br clear="right">

### AI assistants

<img src="docs/screenshots/ai.jpg" alt="AI section with Claude, Gemini and ChatGPT" align="right" width="260">

- Open **Claude**, **Gemini** or **ChatGPT** in your browser with one click.
- **Pin** chats and projects you come back to. Paste a link, or pin one from the
  recent list.
- **Recent chats** (off until you turn it on) lists your latest chats with those
  three from Chrome or Edge history, with their titles.

<br clear="right">

### Messages

<img src="docs/screenshots/messages.jpg" alt="Messages section with app buttons, quick message and contacts" align="right" width="260">

- Open **WhatsApp**, **Telegram**, **Phone Link** or **Google Messages**. Glass
  uses the desktop app if it's installed, the web version otherwise.
- **Contacts:** save people with their number in international form, such as
  +44 7700 900123. Click a contact to open their WhatsApp chat, or use the
  Telegram button next to them.
- **Quick message:** pick a contact, type, and press **Open in WhatsApp**. The
  message is filled in; you press send in WhatsApp.
- **Recent messages** (off until you turn it on) shows the latest WhatsApp,
  Telegram, Phone Link, Messenger, Signal and Discord messages that appeared as
  Windows notifications.

WhatsApp and the others don't let other apps read your chats, so Glass only sees
what Windows shows as a notification.

<br clear="right">

### Mail

<img src="docs/screenshots/mail.jpg" alt="Mail section with provider choice, address and app password" align="right" width="260">

Connect **Gmail**, **iCloud Mail**, **Yahoo Mail** or any provider with IMAP to see
your 10 newest emails: sender, subject, time, and which are unread. The envelope
on the sidebar shows a dot while something is unread, and clicking an email opens
your webmail.

1. Create an **app password** for your mail account (not your normal password):
   - Gmail: [myaccount.google.com/apppasswords](https://myaccount.google.com/apppasswords)
     (needs 2-Step Verification).
   - iCloud: account.apple.com > Sign-In and Security > App-Specific Passwords.
   - Yahoo: Account security > Generate app password.
2. In Glass, open **Mail**, pick your provider, enter your address and the app
   password, and press **Connect**.

Glass signs in only to check, keeps the app password in **Windows Credential
Manager** (not in the data file), opens the inbox read-only so nothing is marked
as read, and checks again every 3 minutes. **Disconnect** removes the password.
Outlook.com can't be connected: Microsoft no longer accepts app passwords for it.

<br clear="right">

### Music

<img src="docs/screenshots/music.jpg" alt="Music section with the volume slider and lyrics panel" align="right" width="260">

Controls whatever is playing in Windows' media controls: Spotify, YouTube in a
browser, Media Player and others.

- Song title, artist and the app playing it.
- Previous, play/pause and next.
- A **time bar** to jump to any point in the track, when the player allows it.
- A **volume slider** for the Windows volume.
- **Lyrics** from [LRCLIB](https://lrclib.net/). Timed lyrics highlight the line
  being sung.

The music button turns blue while something is playing.

<br clear="right">

## Settings

<img src="docs/screenshots/settings.jpg" alt="Settings" align="right" width="260">

- **Profile picture** or a coloured initial.
- **Layout:** vertical sidebar or horizontal bar.
- **Animation:** Standard, or Animated, where the panel slides out from the sidebar
  with light running around its edge and sparks behind the pointer. Animated stays
  off while Windows has animation effects turned off.
- **Open when I sign in:** starts Glass with Windows.
- **Calendars:** connect and remove calendars.
- **Your name**, used in the greeting.
- **Glass tint:** 0% is fully clear. Raise it if text is hard to read over a busy
  wallpaper.
- **About Glass:** links to this page, the
  [Glass website](https://danny19862025.github.io/glass-dashboard/) and
  [Buy Me a Coffee](https://buymeacoffee.com/danny1986).

<br clear="right">

## Privacy

Glass has no account and no server. What leaves your computer, and when:

| Feature | Sent to | What is sent |
| --- | --- | --- |
| Weather | Open-Meteo | The position of the cities you pick, and city names you search for |
| Lyrics | LRCLIB | The song's title and artist, only while the Lyrics panel is open |
| Calendars | Your calendar provider | A download of the calendars you connect |
| Mail | Your mail provider | A read-only sign-in that fetches the 10 newest email headers |

Everything else stays on this computer:

- Recent AI chats are read from a temporary copy of your Chrome or Edge history,
  only for Claude, Gemini and ChatGPT, and only after you turn it on.
- Recent messages are read from Windows notifications only after you turn them on.
  They are held in memory and never written to disk.
- Calendar links work like passwords, so they are kept in your data file only and
  never printed in error messages.
- The mail app password is kept in Windows Credential Manager, never in the data
  file, and is never printed in error messages.

The full [privacy policy](https://danny19862025.github.io/glass-dashboard/privacy.html)
is on the website.

## Where your data is saved

Your tasks, notes, settings and contacts are saved in `dashboard.json`, next to
`Glass.exe`. The widget's position and glass settings are in `widget.json`, next
to that. To keep the data somewhere else, start Glass with `--data <path>` or set
the `GLASS_DATA` environment variable (`--data` wins if both are set).

The Microsoft Store version can't write next to its exe, so it keeps both files in
`%LOCALAPPDATA%\Glass`, which Windows maps into the app's own folder and deletes
when you uninstall it.

Each save writes a temporary file first and then swaps it in, so a crash in the
middle of a save can't leave a half-written file.

## Build from source

You need [Rust](https://rustup.rs/) and the Visual Studio C++ build tools
(**Desktop development with C++**).

```powershell
git clone https://github.com/danny19862025/glass-dashboard.git
cd glass-dashboard
cargo run --release
```

The built app is `target\release\glass-dashboard.exe`. Tests:

```powershell
cargo test --release
```

`cargo test --release -- --ignored` also runs tests that use this computer and the
network: downloading a public Google holiday calendar, reading your browser
history and notifications (they print counts only), and setting the volume to
the level it already has.

The app icon is drawn by `tools/make_icon.py` (plain Python, no libraries) and
embedded by `build.rs`. The website is the plain HTML in `docs/`, published by
GitHub Pages.

## Microsoft Store package

`packaging/` builds Glass as an MSIX package, the format the Microsoft Store takes.
The same exe notices when it runs from a package and then keeps its data in the
app's own folder, uses Windows' Startup apps setting for **Open when I sign in**,
and asks Windows' permission before reading notifications.

You need the Windows SDK (it comes with Visual Studio's C++ tools).

**Try it on this PC.** Turn on Developer Mode (Settings > System > For developers),
then:

```powershell
cargo build --release
./packaging/build-msix.ps1 -Register
```

This installs a test copy. Remove it with
`Get-AppxPackage GlassSidebar.LocalTest | Remove-AppxPackage`.

**Upload it to the Store.**

1. Make a developer account in [Partner Center](https://partner.microsoft.com/dashboard)
   and reserve the app's name.
2. Open the app's **Product management > Product identity** page and copy
   `Package/Identity/Name`, `Package/Identity/Publisher` and
   `Package/Properties/PublisherDisplayName`.
3. Build the package with those values and the name you reserved:

   ```powershell
   ./packaging/build-msix.ps1 -IdentityName "<Identity Name>" -Publisher "<CN=...>" -PublisherDisplayName "<Publisher display name>" -DisplayName "<reserved name>"
   ```

   The `.msix` is written to `%TEMP%\glass-msix`. Leave it unsigned: the Store
   signs it.
4. In the submission, upload the `.msix` under **Packages**. Under
   **Submission options**, explain the restricted `runFullTrust` capability:
   Glass is a desktop (Win32) app built in Rust, and the capability lets it run as
   one. Give the privacy policy URL
   `https://danny19862025.github.io/glass-dashboard/privacy.html` in
   **Properties**, and add screenshots from `docs/screenshots`.

The version comes from `Cargo.toml`, so raise it there before each new submission.
The Store logos in `packaging/Assets` are drawn by
`python tools/make_icon.py --store packaging/Assets`.

## Troubleshooting

- **Glass doesn't open:** install the WebView2 Runtime (see [Install](#install)).
- **"Windows protected your PC":** click **More info**, then **Run anyway**. This
  appears because the exe isn't code-signed yet.
- **Recent messages says Windows isn't letting Glass read notifications:** press
  **Open Windows settings** in that message and allow notification access.
- **Music shows nothing:** Glass sees players that appear in Windows' media
  controls (the box above the volume flyout). Some players don't use them.
- **Building fails with `LNK1104: cannot open file 'msvcrt.lib'`:** your Visual
  Studio is missing the C++ libraries. Install the **Desktop development with
  C++** workload, or build from an "x64 Native Tools Command Prompt for VS 2022".
