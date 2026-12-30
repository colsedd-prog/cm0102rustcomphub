*[Versão em português](README.pt.md)*

# Competition Hub

Championship Manager 01/02 in Rust, with its competitions in files you can edit.

In the original game the leagues and cups are inside the exe, and changing one means patching machine code. Here each one is a file you can open, change, share and play, with an editor for it.

## The game and the editor: you need both

This is not only an editor. It is **two programs that work together**:

| | What it does |
|---|---|
| **The game** (`cm0102-hub-64.exe` or `cm0102-hub.exe`) | CM 01/02 rewritten in Rust, in 64 and 32 bits, with the fixes, the NickPatcher options and the Rust Tweaks. Its engine reads the competitions from files. |
| **The editor** (`cm0102-hub-editor.exe`) | Writes those files: rules, calendar, table lines, menus, new nations. |

**The files only work in this game.** In the original `cm0102.exe`, patched or not, the competitions are inside the code and nothing reads the files: whatever you edit will not show there. You can play without ever opening the editor, but you cannot use the editor without this game.

Every release brings the two together, and may fix either one. Always update all three programs and the `catalogo` folder together.

![The competition editor](docs/images/editor/04-catalogue-competition.png)

- **An editor of competitions.** Rules, clubs, stages, dates, prizes, cards, transfer windows, promotion and relegation.
- **A catalogue of 1,107 competitions**: 218 countries, the continental cups and the national teams, in 33 formats and several seasons. [The whole list](docs/catalogue/README.md).
- **New playable nations**, made from the clubs your database already has.
- **Lines and symbols in the league tables**: champion, qualified, play-off, relegated, in your colours.
- **Your own Competitions menus**, with submenus.
- **A calendar generator**, and every date open to change by hand.
- **An editor inside the game**, for players, staff and clubs, with undo.
- **NickPatcher and Rust Tweaks inside the game**: more than 150 switches on two screens, all off until you want them.
- **32 and 64 bits**, from the same source. No DLL, no CD, no registry, no installer.

> [!WARNING]
> **This is a first version and it will have bugs.** A game with free rules has far more combinations than anyone can test alone. Save often and in more than one slot, try a new format on a test career first, and [tell us what broke](#it-needs-testers).

## Your database needs the clubs

The catalogue brings the **rules** of a competition: format, dates, who goes up and down. It does not bring clubs. The game looks for them in your `Data` folder, and it can only play a competition whose clubs are there, with the right names.

- **Nothing new is on when you install.** The game plays the competitions your database has. What you want from the catalogue, you choose.
- Before you use one, its page says how many clubs your database has for it and which ones it did not find.
- When clubs are missing, the game completes the division with others, or leaves the competition out for that season.
- You can use a file as it is, or change it to fit your database: fewer clubs, other clubs, another format.

**Brazil is an example.** All 99 competitions of 2026 are mapped, but only the ones the community databases have come turned on: Séries A to D, the Copa do Brasil, the Supercopa and twelve state championships. The lower state divisions and the smaller states are there, turned off. Turn one on when your database has its clubs, and look at the calendar: many championships at once fill it up.

## Lines and symbols in the tables

The original game marks the champion, promotion and relegation in one colour. Here each line has its own name, letters, colour and stroke, and the editor draws the table as the game will show it. Start from a ready-made set and change what you like.

| European league | Brazilian league |
|---|---|
| ![Champions, Champions League, UEFA Cup, relegated](docs/images/lines-europe.png) | ![Champions, Libertadores, Sudamericana, relegated](docs/images/lines-brazil.png) |
| **C** champion, **CL** Champions League, **U** UEFA Cup, **R** relegated | **C**, **L** Libertadores, **PL** its qualifying round, **S** Sudamericana, **R** |

| Promotion and relegation | One line, up close |
|---|---|
| ![Promoted, play-off, relegated](docs/images/lines-promotion.png) | ![Name, letters, colour, stroke](docs/images/lines-edit.png) |
| **P** promoted, **PO** promotion play-off, **R** relegated | Its name, letters, colour, places and stroke |

A line only shows. Who goes up and who goes down is said by the rules of the league, and the editor warns you when the two disagree. A career you have already started shows the new lines too.

## Menus your way

Drag the rows of the Competitions menu, put them in submenus, rename or hide them.

| By continent | England, with a submenu of cups | Brazil, with the state championships apart |
|---|---|---|
| ![Menu by continent](docs/images/menus-continents.png) | ![England](docs/images/menus-england.png) | ![Brazil](docs/images/menus-brazil.png) |

## New playable nations

Click the **+** beside the country. Start from the ready set of the catalogue, from the rules of another country, or from zero, with the clubs of your database. Everything is on [one page](docs/COMPETITION_EDITOR.md#new-competition-and-new-nation): competitions, clubs, calendar, money and the rules of the country.

![Romania, from the catalogue](docs/images/editor/08-new-nation.png)

This is the newest part and the one that most needs testing: a small nation may lack clubs or players for the format you choose.

## The calendar: generate it, then adjust it

Say when the season starts and ends, the days of the week, the rest between rounds and what to avoid. The generator shows the season on a year map. Nothing changes until you accept, and then each round can be moved by hand: date, weekday, time and TV matches. Clashes with national-team dates and other competitions are marked.

| The generator and its preview | Its settings | What it avoids, and the dates by hand |
|---|---|---|
| ![Preview](docs/images/calendar-made.png) | ![Settings](docs/images/calendar-settings.png) | ![Clashes](docs/images/calendar-clash.png) |

[The whole editor, screen by screen](docs/COMPETITION_EDITOR.md), in light mode and [in dark mode](docs/COMPETITION_EDITOR.md#dark-mode).

## NickPatcher, inside the game

**The usual NickPatcher does not work on this exe.** It changes bytes at fixed addresses of the original `cm0102.exe`, and here the code is another: those addresses do not hold the same thing. Please do not run it on these exes.

So its options came inside: **131 of them**, on a screen of their own, for each player to set up as they like. No exe to patch: turn one on, turn it off.

All of these ideas are **Nick's** ([nckstwrt/CM0102Patcher](https://github.com/nckstwrt/CM0102Patcher)), with the Saturn and Tapani patches it carries. They changed how this community plays. We wrote each one again from what it does; no code of his was copied. Thank you, Nick.

| Where they are | Starting a career | Names, countries and leagues |
|---|---|---|
| ![Game Settings](docs/images/game-settings.png) | ![NickPatcher](docs/images/nickpatcher-career.png) | ![NickPatcher](docs/images/nickpatcher-names.png) |

- **Start in any year**, with the yearly packs from 2020 to 2026 and Saturn v1 to v9.
- **Nine on the bench and five changes**, everywhere or country by country.
- **Today's transfer windows** in 27 countries, more loans and longer ones.
- **No work permits**, and limits on foreigners lifted, for all or by country.
- **Take over any club**, see every vacancy, apply for any job.
- **Tapani's regens**, regen fixes, attributes above 20.
- **What you see**: attributes in colours or stars, hidden attributes, finances of any club, a better search.

## Rust Tweaks, inside the game

The [Rust Tweaks](https://github.com/CM0102-Rust/CM0102-Rust-Tweaks) go deeper into how the world of the game lives. **26 features** with 85 finer settings, for careers that go on for decades.

| Regens | Grey players |
|---|---|
| ![Regens](docs/images/rust-tweaks-regens.png) | ![Grey players](docs/images/rust-tweaks-grey.png) |

- **Regens**: one intake day a year, a club for every youngster, the chance of each age, names of their own country, and good ones for clubs of their level.
- **Grey players** as good as the club they play for, and you can sign one as a real player.
- **How players develop**, and what happens to those nobody wants.
- **Loans** that make sense: clubs lend youngsters where they will play.
- **Crowds** that follow results, and **stadiums** that grow when they are full.
- **Clubs that turn professional**, by division or by reputation.
- **Job offers by merit**, and any national team from the first day.

Everything is off when you first open the game. [Every option, one by one](docs/OPTIONS.md).
## Install

You need a working CM 01/02 folder (3.9.68) and Windows 10 or 11.

1. Download the zip from [Releases](../../releases) and extract it into the game folder, beside `cm0102.exe`. No file of your game is replaced.
2. Open `cm0102-hub-64.exe`. If it does not open on your PC, use `cm0102-hub.exe`: same game, 32 bits.
3. To edit competitions, open `cm0102-hub-editor.exe`, save, and start a new career.

It uses the database in your `Data` folder. More in the [quick start](docs/QUICK_START.md).

## It needs testers

What helps most:

- a career of several seasons with a format from the catalogue: does each season begin, end and send the right clubs up and down?
- a nation you made yourself;
- your favourite database, with the leagues you always play.

Open an [issue](../../issues) with the version, the database, the leagues you chose, the date in the game and the file `ddraw.log`. A save from just before the problem is worth more than any description.

What is known to be missing or different is in [known limits](docs/KNOWN_LIMITS.md).

## How it was made

The game's code was read from the original exe and written again in Rust, routine by routine, each one compared with the original while the game ran. That work, with its documents and tests, is the [CM0102](https://github.com/CM0102-Rust/CM0102) project, whose releases stay as close to the original as possible. Competition Hub is the version where the competitions can be edited.

[Build it yourself](docs/BUILDING.md) · [Competition files](docs/COMPETITION_FILES.md) · [Options](docs/OPTIONS.md) · [Editor in the game](docs/IN_GAME_EDITOR.md) · [Credits](docs/CREDITS.md)

The source is under the [MIT licence](LICENSE). Championship Manager 01/02 belongs to Sports Interactive and Eidos; this is a fan project, and nothing of the game's data is here.
"# cm0102rustcomphub" 
