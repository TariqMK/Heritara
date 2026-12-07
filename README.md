![Heritara. Your family tree. Your file. Offline.](assets/banner.png)

Build your family tree on your own computer and keep it in a standard file other genealogy apps can open. Works offline. Sends no data.

**Contents:** [What it does](#what-it-does) · [Privacy](#privacy) · [Download](#download) · [How to use](#how-to-use) · [Report a problem](#report-a-problem) · [For developers](#for-developers) · [Licence](#licence)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/tree-dark.png">
  <img src="assets/screenshots/tree-light.png" alt="Heritara with the Tree view open: the people list on the left and a five-generation family chart, oldest generation at the top" width="840">
</picture>

## What it does

Heritara is a desktop app for Windows, macOS and Linux. It helps you record your family and see how everyone is connected. Your tree is saved as a GEDCOM 7 file, the standard format for family trees, so you are never locked in.

### Your family, connected

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/person-dark.png">
  <img src="assets/screenshots/person-light.png" alt="The Person view for Eleanor Ashworth: her parents, partner and children as cards above her name and birth details" width="840">
</picture>

Add people with their names, sex, and birth and death dates and places. Each person shows their parents, partners and children together, so you see their close family at a glance. Select anyone to go straight to them.

### See your whole family

The Tree view shows everyone in your file on one chart. The oldest generation is at the top, and each generation below it is one row. Partners sit side by side, and their children are centred below them. When a marriage joins two families, the partner's family is placed beside the couple. Each family's line to its children is drawn at its own height, so lines from different families never run together. Point at a person to highlight the lines up to all their ancestors. Trees with tens of thousands of people open and scroll without delay.

### See anyone's ancestors

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/pedigree-dark.png">
  <img src="assets/screenshots/pedigree-light.png" alt="The Pedigree view for Eleanor Ashworth: her parents, grandparents and great-grandparents in columns to the right" width="840">
</picture>

The Pedigree view puts one person on the left and their parents, grandparents and great-grandparents in columns to the right, up to six generations. Select any ancestor to move the chart to them. A big tree never gets messy, because the chart always shows one person's line at a time.

### Save a chart as an image

Save the Tree or Pedigree chart as a PNG or SVG image to print it or share it. Choose a light or dark background, and the whole chart or only the part you see.

### Dates the way you write them

Type "12 March 1890", "about 1900" or "between 1890 and 1895". Heritara saves each one as a standard GEDCOM date. If you type something that isn't a date, like "the winter of the big snow", Heritara keeps your words as they are.

### Find anyone in seconds

Search by name or year. Accents don't matter, so "zoe" finds Zoë.

### Change your mind safely

Undo and redo every change. Heritara asks before you close a tree with unsaved changes, and it never changes your file until you select **Save**.

### Open format, no lock-in

Your tree is a standard GEDCOM 7 file, so you can move your research to another app at any time. Heritara keeps everything in a file from another app, even details it doesn't use itself.

Many genealogy apps and websites can't open GEDCOM 7 yet. For those, export a GEDCOM 5.5.1 copy of your tree.

### Bring your old trees with you

Open GEDCOM 5.5 and 5.5.1 files from older genealogy apps, including files with old character sets. Heritara converts them to GEDCOM 7 and shows you what changed. Your original file stays as it was.

## Privacy

- Heritara works offline. Your family tree never leaves your computer.
- No accounts, no tracking, no adverts.
- You choose where your family tree files are saved. Heritara changes a tree file only when you select **Save**. Opening an older GEDCOM file never changes it.
- Settings and the log file are kept in the `Heritara-data` folder next to the app. Move the app and the folder together, and everything comes with it.
- The app keeps a log file, `Heritara.log`, in the `Heritara-data` folder. It records what the app does and any errors, including file names, to help fix problems. It never leaves your computer unless you send it. To find it, select **View Logs** in Settings.
- When you select the version number, the app asks GitHub (api.github.com) for the latest release. It sends nothing else and nothing is downloaded.
- **Report a Problem** opens a page on GitHub in your browser. Nothing is sent until you submit it there.

## Download

Heritara runs on Windows 10 or later, macOS on Apple Silicon (M1 or newer), and 64-bit Linux.

1. Go to the [Releases page](https://github.com/TariqMK/Heritara/releases).
2. Download the file for your computer:
   - Windows: `Heritara-vX.Y.Z-windows-x64.exe`
   - macOS: `Heritara-vX.Y.Z-macos-arm64.zip`
   - Linux: `Heritara-vX.Y.Z-linux-x64.tar.gz`
3. Put Heritara in a folder you can change, for example Documents or Applications. Heritara creates its `Heritara-data` folder next to itself.
4. Open Heritara.

> [!IMPORTANT]
> On Linux, Heritara needs WebKitGTK 4.1. Most desktop Linux systems already have it. On Ubuntu or Debian, install it with `sudo apt install libwebkit2gtk-4.1-0`.

### Opening on macOS

Heritara isn't notarised by Apple, so macOS shows a warning the first time you open it. This is expected and doesn't mean the app is harmful.

1. Open Heritara and click **Done** on the warning.
2. Open **System Settings → Privacy & Security**, scroll down to the message saying "Heritara" was blocked, and click **Open Anyway**.
3. Enter your password, then click **Open** on the next prompt. You only need to do this once.

<details>
<summary>If you use Terminal</summary>

You can run this instead:

    xattr -dr com.apple.quarantine "/Applications/Heritara.app"

</details>

## How to use

### Start a family tree

1. Open Heritara.
2. Select **New Tree**.
3. Select **Add Person**.
4. Type the person's **Given names** and **Surname**, and choose their sex.
5. Type the **Date** and **Place** for **Birth** and **Death**, if you know them. Each field is kept when you move to the next one.

### Add relatives

1. Select a person in the list.
2. In the family panel, select **Add Parent**, **Add Partner** or **Add Child**.
3. Type a name.
4. Select the person from the list, or select **Add "…" as a new person**.

To go to a relative, select their card. To remove a relationship, point to the card and select **×**. This removes only the link, not the person.

### See the whole family

1. Select **Tree** at the top of the window, or press ⌘3 (Ctrl+3).
2. To see everyone at once, select **Fit**.
3. To move around the chart, drag it with the mouse.
4. To zoom, turn the scroll wheel, pinch on a trackpad, or select **−** or **+**. Select the percentage to go back to 100%.
5. Point at a person to highlight them and the lines up to their parents, grandparents and earlier ancestors.
6. Select a person to highlight them. The list on the left shows the same person.
7. To edit a person, double-click them, or select them and select **Edit Person**.

Select someone in the list on the left to move the chart to them. People who are not linked to the rest of the family are shown on the right.

### Explore ancestors

1. Select a person in the list.
2. Select **Pedigree** at the top of the window, or press ⌘2 (Ctrl+2).
3. Select an ancestor to move the chart to them. Select **‹** to go back.
4. Choose **3**, **4**, **5** or **6** to show more or fewer generations.
5. To add a missing parent, select **Add Father** or **Add Mother** in an empty place.
6. To edit the person in the middle, select **Edit Person**.

A **›** next to a name means there are more ancestors. Select that person to see them. If the same ancestor appears twice, for example when cousins married, their second box is dashed and marked **Repeated**.

### Save a chart as an image

1. Open the **Tree** or **Pedigree** view.
2. Select **Export Image…** above the chart. On macOS, you can also select **File > Export Image…**.
3. Choose the **Format**: **PNG** for any image viewer, or **SVG** to stay sharp at any size.
4. Choose the **Theme**: **Light** or **Dark**.
5. Choose the **Area**: **Whole Chart**, or **Visible Part** for only what you see in the window.
6. Select **Export…**, then choose a name and a folder.

The image shows names and years only. It doesn't show the selection or the **Add Father** and **Add Mother** buttons. A PNG is saved at twice the screen size, so text stays sharp. A very large tree is saved smaller, because a PNG can't be bigger than 16,000 px on a side.

### Save and open trees

1. To save, select **Save** or press ⌘S (Ctrl+S on Windows and Linux).
2. The first time, choose a name and a folder for the file.
3. To open a tree, select **Open…** or press ⌘O (Ctrl+O). Choose a `.ged` file.

> [!TIP]
> Press ⌘Z (Ctrl+Z) to undo a change and ⌘⇧Z (Ctrl+Y) to redo it. Press ⌘F (Ctrl+F) to search. Press ⌘[ and ⌘] (Alt+Left and Alt+Right) to go back and forward between people.

### Open an older GEDCOM file

1. Select **Open…** and choose the file.
2. Read the bar at the top of the window. It shows which GEDCOM version the file uses.
3. To see what Heritara converted, select **What Changed**.
4. Select **Save as GEDCOM 7…**. Heritara suggests a new name next to the original, for example `Smith (GEDCOM 7).ged`.

> [!NOTE]
> Heritara never saves over the older file. Keep it if another app still needs GEDCOM 5.5.1.

### Share with an app that can't open GEDCOM 7

1. Open your tree.
2. Select **Export GEDCOM…** at the top of the window. On macOS, you can also select **File > Export as GEDCOM 5.5.1…**.
3. Choose a name and a folder. Heritara suggests a name like `Smith (GEDCOM 5.5.1).ged`.
4. Import that file into the other app.

The export is a copy. Your tree and its GEDCOM 7 file don't change. A few GEDCOM 7 details have no place in GEDCOM 5.5.1. Heritara keeps them in the file, but other apps may ignore them. The message after the export tells you if this happened.

### Delete a person

1. Select the person.
2. Select **Delete Person** at the bottom of their page.
3. To bring them back, select **Undo** in the message at the top.

### Check for updates

1. Select the version number next to **Heritara** at the top of the window.
2. Read the result. If a new version is available, select **Open release page** to download it.

### Find the log file

1. Select the **Settings** button (gear icon) at the top right.
2. Select **View Logs**. The log file opens in Finder, File Explorer or your file manager.

On macOS, you can also select **Help > View Logs**.

## Report a problem

Found a bug or have an idea? Tell us on GitHub. You need a free GitHub account.

- In the app, select **Settings > Report a Problem…** (on macOS also **Help > Report a Problem…**). It fills in your version and system for you.
- Or use these links: [Report a bug](https://github.com/TariqMK/Heritara/issues/new?template=bug.yml) · [Suggest an idea](https://github.com/TariqMK/Heritara/issues/new?template=idea.yml)

## For developers

Building the app yourself or changing it? Everything you need is below.

<details>
<summary><strong>Run from source</strong></summary>

You need:

- [Node.js](https://nodejs.org/) 24 or later
- [Rust](https://rustup.rs/) (stable)
- The [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system (Xcode Command Line Tools on macOS, WebView2 and the C++ build tools on Windows, WebKitGTK 4.1 on Linux)

Steps:

1. Install the dependencies: `npm install`
2. Start the app: `npm run tauri dev`

Run from source, the app keeps its data in `Heritara-data/` in the project folder. Git ignores this folder.

Heritara is built with [Tauri 2](https://tauri.app/) (Rust) and [SvelteKit](https://svelte.dev/) with TypeScript. The Rust code is in `src-tauri/`. The interface is in `src/`.

</details>

<details>
<summary><strong>Run the tests</strong></summary>

1. Interface tests: `npm test`
2. Formatting and type checks: `npm run lint`
3. Rust tests: `cd src-tauri && cargo test`

To fix formatting, run `npm run format` and `cargo fmt` (in `src-tauri/`).

</details>

<details>
<summary><strong>Check a build</strong></summary>

Every build has two built-in checks. Neither one goes online or writes beside the app.

1. Self-test: run `Heritara --self-test` (on macOS, `Heritara.app/Contents/MacOS/Heritara --self-test`). The app starts with a hidden window, checks its interface, icon and GEDCOM code, then prints `Heritara vX.Y.Z` and exits with code 0. If something is missing, it prints what failed and exits with code 1.
2. End-to-end check: run `python3 scripts/check_e2e.py --app <path to the Heritara executable>`. The script drives the app's own commands on a made-up family in a new temporary folder: open an older GEDCOM file, edit, undo, save, reopen and export to GEDCOM 5.5.1. It checks the files on disk after each step and ends with `RESULT: PASS` or `RESULT: FAIL`. It needs Python 3 and nothing else.

> [!NOTE]
> The self-test needs a display. On a Linux machine without one, run it with `xvfb-run`.

</details>

<details>
<summary><strong>Update the icon and brand images</strong></summary>

The icon, banner, social card and brand board are made by one script. Don't edit the images by hand.

You need [uv](https://docs.astral.sh/uv/). It fetches PySide6 the first time the script runs.

1. Change the icon in `assets/icon/heritara.svg`, or the name, tagline or colours in `assets/brand.json`.
2. Run `uv run assets/make_assets.py` from the project folder.

The script writes the icon files in `assets/icon/`, `src-tauri/icons/` and `static/favicon.png`, and `assets/banner.png`, `assets/social-card.png` and `assets/brand-board.png`.

> [!NOTE]
> If you change the colours in `src/routes/+layout.svelte`, copy the new values into `assets/brand.json` first.

The GitHub social preview is a repository setting. To change it, open **Settings**, then under **General** go to **Social preview**, select **Edit** > **Upload an image** and choose `assets/social-card.png`.

</details>

<details>
<summary><strong>Update the screenshots</strong></summary>

The README screenshots come from the real window with a made-up family. They don't use your files or settings.

1. The first time only, install the browser the script uses: `npx playwright install chromium`
2. Run `npm run screenshots` from the project folder.

The script writes the Person, Pedigree and Tree views in light and dark to `assets/screenshots/`. To change the sample family or the views, edit `assets/make_screenshots.mjs`.

</details>

<details>
<summary><strong>Creating a Release</strong></summary>

Releases are built by GitHub Actions. Nothing is committed to any branch during a release.

1. On GitHub, open **Actions > Release**.
2. Select **Run workflow**.
3. In **Use workflow from**, select `main`.
4. Select the release type:
   - **draft**: only you can see it. Publish it from the Releases page when ready.
   - **public**: everyone can see it at once.
5. Select which part of the version goes up: **patch** (1.2.3 → 1.2.4), **minor** (1.2.3 → 1.3.0) or **major** (1.2.3 → 2.0.0).
6. Select **Run workflow**.

The workflow runs the tests first. It then builds Windows x64, macOS Apple Silicon and Linux x64 versions and runs the self-test on each build. When all builds succeed, it tags the built commit and creates the release with the three files attached.

The version is worked out from the highest existing `vX.Y.Z` tag or release, drafts included. The source always says `0.0.0-dev`; the workflow writes the real version into `src-tauri/Cargo.toml` on the build machine only.

**Branch builds:** to test work that isn't ready for `main`, select that branch in **Use workflow from**. The version gets the branch name and a build number, for example `v1.5.0-new-sync.1`. A draft is visible only to you. Public makes a GitHub pre-release, which is never shown as the latest release.

No secrets are needed. The macOS build is not signed or notarised.

</details>

## Licence

Heritara is free software under the [GNU General Public License v3.0](LICENSE).
