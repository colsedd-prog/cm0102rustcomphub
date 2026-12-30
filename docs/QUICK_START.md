# Quick start

## Play

1. Extract the zip into your CM 01/02 folder, beside `cm0102.exe`. Nothing of the game is replaced.
2. Open `cm0102-hub-64.exe` (or `cm0102-hub.exe`, in 32 bits).
3. Windows may say it protected your PC, because the program is not signed: **More info**, **Run anyway**.
4. The game opens in a window, at 800x600. Other sizes, up to 1920x1080, are in **Game Settings**.
5. **If your database is not the original one of 2001**, choose its year before you start: **Game Settings**, **NickPatcher**, **Starting a career**, **Year the career starts in**. Otherwise the career begins in 2001 with the players of today. Leave the packs by year off if you use competitions of the catalogue.

Do not run NickPatcher on these exes: it looks for the code of the original one. Its options are already inside.

With nothing turned on, it plays as the original with its bugs fixed. The switches are in **Game Settings**: the buttons **NickPatcher** and **Rust Tweaks**.

If the folder is inside *Program Files*, copy it somewhere else first, such as `C:\Games`: Windows does not let programs write there.

## Updating

Close everything and replace the three programs and the `catalogo` folder. Your `options.cfg` and your `central` folder stay. A competition you already took from the catalogue keeps the rules it had: open the editor, and its first page tells you which sets came from an older catalogue, with the button **Bring it up to date**. Then **Save**. Careers in progress keep their rules.

## The two programs

The game (`cm0102-hub-64.exe`) plays the competitions, and the editor (`cm0102-hub-editor.exe`) writes them. The files only work in this game, not in the original `cm0102.exe`. When you update, take all the programs and the catalogue from the same release.

## Your first competition

1. Open `cm0102-hub-editor.exe`. If it asks, choose the folder of the game.
2. **Catalogue**, **England**, **2026/27**, **Use the whole set**.
3. Read what it says it will change, and which clubs your database does not have, and **Save**.
4. Start a **new career** with England. The game checks the files, tells you what it did, and begins.

To go back, delete what is new in the `central` folder, or undo in the editor before saving. Careers you had before are not touched.

## Sharing

**Make a pack** puts everything in one `.json`. Whoever receives it puts it in the `central` folder, or uses **Import**.

## Saves

- Saves of the original game open here.
- A career with competitions from files needs this version: do not open it in the original exe.
- A 32-bit and a 64-bit exe open each other's saves. Above 4 GB, a save opens only here.
- Save in more than one slot. This is a first version.

## Removing it

Delete the two `cm0102-hub` exes, `cm0102-hub-editor.exe`, `options.cfg` and the folders `central` and `catalogo`.
