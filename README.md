# Font Manager

Browse every font you own, preview any of them without installing it, and switch
individual styles on and off when you need them. It also searches Google Fonts,
so you can try a family and activate it in one step.

Font Manager runs on Windows, macOS and Linux, and it's free and open source.

![Your library as a list, with search, filters and sort across the top](docs/screenshots/library.png)

## Install

Download the installer for your system from the
[latest release](https://github.com/koee-works/fontman/releases/latest).

| System | File | Notes |
| --- | --- | --- |
| Windows | `.msi` or `-setup.exe` | Windows may show a SmartScreen warning: choose **More info**, then **Run anyway**. |
| macOS | `.dmg` (Apple silicon) | Open the disk image and drag Font Manager to Applications. The first time, right-click it and choose **Open**. |
| Linux | `.AppImage`, `.deb` or `.rpm` | The AppImage runs as it is: mark it executable and open it. |

The installers aren't signed with a paid Windows or Apple certificate, which is why
those warnings appear.

## Getting started

1. **Open the app.** It lists the fonts already installed on your computer. They
   show a lock: your system owns them, so they're always on.
2. **Add your fonts.** Use the folder-plus button beside **Folders** in the sidebar and
   pick a folder where you keep fonts. Font Manager reads it and keeps watching it, so fonts you add
   or remove later appear within a few seconds. You can also drop a folder, font files
   or a ZIP straight onto the window.
3. **Switch fonts on and off.** The circle beside a family or style turns it on or
   off. A half-filled circle means some styles are on. Other apps see the font
   straight away, with no restart and no copying files into a system folder.

Fonts in your folders stay where they are, and so does a folder you drop on the window.
Font files and ZIPs you drop are copied into **Added fonts**, a folder the app keeps for
them, so you can delete the originals. When a ZIP holds a variable font and the same
styles again as single files, only the variable font is added. Switching a font on registers it with
your system; switching it off removes it again.

## Find the right font

Searching, filtering and sorting are all in the bar above the list.

![The weight filter, showing how many families have each weight](docs/screenshots/filter-weight.png)

- **Search** by family name. Put a phrase in quotes to match it exactly, and a minus
  sign before a word to leave it out: `"fira sans"` or `sans -mono`. A typo like
  `montsrat` still finds Montserrat.
- **Filter** by category (serif, sans serif, handwriting and so on), status, traits,
  weight, scripts such as Cyrillic or Japanese, OpenType features such as small
  capitals or old-style figures, width, number of styles, tags and file format. Each filter shows how many families match every choice before you pick
  it, so you never land on an empty list. Filters you've set show as chips you
  can remove one by one. In a narrow window, the ones that don't fit move under
  **More filters**, which shows a count when any of them are set.
- **Sort** by name, number of styles, date modified, weight range, activation and more, and reverse the order
  with the button beside it. While you're searching, the best match comes first.

Your sample text and size apply to every row. Type your own words in the box at the
top to see how a design reads, or leave it empty to see each family's name in its
own typeface. Switch between a list and a grid with the buttons beside it.

## Look closely

Click a family to open the inspector on the right. It shows the specimen and
details, and has tabs for a waterfall of sizes, the OpenType features the font
supports, and every character it contains. Variable fonts get a slider for each axis.
The switch at the top shows whether the style is on and turns it on or off.

![The inspector showing an active font with its specimen and details](docs/screenshots/inspector.png)

![The waterfall tab, one line at every size from 72 down to 14](docs/screenshots/waterfall.png)

## Panels

The window has three panels around the list: the sidebar on the left, the inspector
on the right, and the outlines panel along the bottom. Their buttons sit at the
corners of the status bar. Each shows whether its panel is open, and an open panel
gets a second button beside it that expands it or brings it back.

![The sidebar, inspector and outlines panel open together](docs/screenshots/panels.png)

- **Outlines and metrics** (Ctrl+J, or ⌘+J on a Mac) draws the open font's letters
  from their actual outlines, on the font's own ascender, cap height, x-height,
  baseline and descender. **Points** shows the points and handles that shape each
  curve; click a letter for its spacing. It starts with your sample text and follows
  the inspector's axis sliders.
- **Expand** either panel for a closer look. The outlines panel rises to most of the
  window, and the inspector widens, leaving a strip of the list in view. Escape or
  the same button brings it back.

![The outlines panel expanded, drawing R, a and g with their points and metrics](docs/screenshots/outlines.png)

![The inspector widened over most of the window](docs/screenshots/inspector-wide.png)

When a font can't be shown, every panel says why in the same words, such as **File
moved or deleted** or **This file is damaged**, with **Rescan** and **Show in
folder** to fix it.

Other tools sit under **Tools** in the sidebar:

- **Compare** puts two styles on the same text, side by side or as an overlay that
  shows where their shapes differ.
- **Style viewer** sets a heading font and a body font on a sample page, to check
  how they work as a pair.
- **Duplicate files** finds fonts saved more than once and moves the extra copies
  to the Trash or Recycle Bin. It never deletes outright.

![Two styles compared side by side, with a table of their differences](docs/screenshots/compare.png)

## Organize

- **Collections** group styles you use together for a project, so you can switch
  them all on and off at once.
- **Tags** label families however you like, such as Headlines, Body or Client work.
  Filter by them in the bar above the list.
- **Drag and drop.** Drag a family onto a collection or tag in the sidebar.
- **Select several** with the checkbox under each on/off circle. It appears when you
  point at a row, and on every row once something is selected. A bar at the bottom
  then lets you activate, deactivate, collect or tag them together.

## Google Fonts

Choose **Google Fonts** in the sidebar to browse the whole catalog with the same
search, filters and sort as your library, plus category, scripts and variable axes.
Each family previews in its own typeface without downloading it.

![The Google Fonts catalog with Download and Activate buttons on each family](docs/screenshots/google-fonts.png)

- **Activate** downloads a family and turns it on in one step.
- **Download** saves it to your library without turning it on.
- Open a family's arrow for a closer look before you decide.
- Downloaded families can be switched on and off right there, and show **Update**
  when Google publishes a new version.

Google asks for a free API key. **Settings → Google Fonts** walks you through
getting one. The key is kept in your system's keychain where there is one, and
Font Manager talks to Google only to fetch the catalog and the font files.

## From a terminal

The `fontman` command finds fonts and switches them on and off without opening the
app. Scripts and AI tools that can run commands can use it too.

```sh
fontman search grotesk --weight 700
fontman on "Inter Bold"
fontman match fonts.txt
```

Linux packages include it. On Windows, macOS or the AppImage, choose **Add command**
in **Settings → Library**. Type `fontman help` for the rest.

### AI tools

Assistants such as Claude Code and Codex can use your library too: find fonts, check
which ones a project needs, and, if you allow it, switch them on. **Settings → AI
tools** has the line that connects each one:

```sh
claude mcp add --scope user fontman -- fontman mcp
codex mcp add fontman -- fontman mcp
```

Connected tools can only look until you allow more there. Changes they make show in
the app with the tool's name and **Undo**. They can't delete anything. What a tool
looks up, such as font and tag names, goes to the AI service you use with it; file
locations stay out unless you allow them.

## Make it yours

Open **Settings** with Ctrl+, (⌘+, on a Mac), or the gear in the status bar. You can
choose light, dark or follow your system, pick a theme, set the spacing to condensed,
regular or comfortable, and turn motion off or down.
The command palette (Ctrl+Shift+P, or ⌘+Shift+P) runs any action by name.

Turned the wrong fonts on or off? Choose **Undo** in the message, or press Ctrl+Z (⌘+Z on
a Mac).

![The same library in dark mode](docs/screenshots/dark.png)

Font Manager comes with the One, Ayu and Gruvbox themes. To add more, import a
theme made for the Zed code editor: browse them at
[zed.dev/extensions](https://zed.dev/extensions?filter=themes) and download the
theme's `.json` file.

![The settings window](docs/screenshots/settings.png)

## Updates

To update, install the new version from the
[releases page](https://github.com/koee-works/fontman/releases) over the old one.
In-app updates (**Update and restart** in Settings → About) are built in and will
start working once releases are signed for them.

Updating keeps everything: your folders, collections, tags, which fonts are on, your
Google key, your theme and your settings. You can also install a newer version over
the old one. Before a new version first opens your library, it makes a backup, and
the last five are kept. **Settings → About → Show backups** opens them.

## Questions

**Where is my data?** In your user data folder, not next to the app. Uninstalling
leaves it in place unless you choose to remove app data.

**Can I move my tags and collections to another computer?** Yes. **Settings → Library →
Export** saves your tags, collections and style viewer pairings to one file, and
**Import** adds them to what's on the other computer without removing anything. Copy
your font files across yourself.

**Does it change my font files?** No. It reads them and records what it finds in its
own index.

**A font says "File moved or deleted".** Its file isn't where Font Manager last saw
it. Choose **Rescan** to look again, or **Show in folder** to see where it was.

**Why can't I switch off some fonts?** The ones with a lock are installed by your
operating system. Only fonts in folders you added can be switched off.

**Something is wrong.** Please [open an issue](https://github.com/koee-works/fontman/issues)
and say which system you're on and the version shown in Settings → About.

## For developers

Building from source, how each part works, and how it's tested are in
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md). The visual design is in
[DESIGN.md](DESIGN.md). The app is built with Rust, Tauri 2 and Svelte 5.

## License

MIT. Icons are from [Lucide](https://lucide.dev); see [licenses](licenses).
