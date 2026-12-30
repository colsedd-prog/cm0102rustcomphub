# The competition editor, screen by screen

`cm0102-hub-editor.exe` opens beside the game and works on the `central` folder. It never touches your exe or your database. **The files it writes only work in `cm0102-hub.exe` and `cm0102-hub-64.exe`**: the original game does not read them. The game reads the files when a **new career** starts, and the career keeps its rules in the save.

**In short:** open a competition or take one from the catalogue, change it, look at the line at the foot of the window (it says what is wrong), save, start a new career.

- **Everything can be undone**, step by step, until you save.
- **PT / EN** and the light or dark mode are at the top right.
- **Red is an error, amber is a warning.** The game also checks every file when it starts and says what it had to put right.
- **The marks of the list at the left are not warnings.** A lilac dot is a file you edited, a blue one is new, a ring means not saved yet, and the box means it came from a pack. Yellow and red are for warnings and errors alone. The key is at the top of the list.
- **After you update the programs**, the first page tells you when a set you had taken came from an older catalogue, and has the button **Bring it up to date**. If you changed something in it, it says that the change is lost by updating.
- **In a folder that has a pack**, a file you changed has the button **Back to the pack's**: it goes back to what the pack brings, not to the original game.

## Home

What your folder has, what you changed, and where to begin.

![home](images/editor/01-home.png)

## The catalogue

1,107 competitions as they are, or were, really played. Look for a country, a tournament or a format. Each one says how it works, when it is played, what is not as in reality, and what changes in your game if you use it. Undo takes it all back.

![catalogue](images/editor/02-catalogue.png)

![catalogue country](images/editor/03-catalogue-country.png)

![catalogue competition](images/editor/04-catalogue-competition.png)

![catalogue brazil](images/editor/05-catalogue-brazil.png)

![catalogue search](images/editor/06-catalogue-search.png)

## New competition and new nation

**A new country is one page.** Search for it at the left. In green is what the catalogue has ready; "no file" means that nobody has written the rules of that competition yet. Click the **+** beside the country.

![find a country](images/editor/08-find-a-country.png)

1. **Start from** the ready set of the catalogue, the rules of another country, or zero. The season comes from your database, and you can only choose seasons that have a file.
2. **Competitions**: untick what you do not want. Clubs, Rules, Calendar and Money open right there. An amber note says when your database has fewer clubs than the competition asks for.
3. **Rules of the country**: bench, substitutions, foreigners, transfers, cards, awards. The number that goes up and down is one for both sides. Where a play-off or a group decides, each league says how in its stages.
4. **Use it in my game**, then **Save**, then start a new career with the country chosen. Without Save, nothing reaches the game. Before that, the page says what is still wrong and whether the leagues ask for more clubs than your database has. Ctrl+Z takes back what you did on this page alone.

![new nation](images/editor/08-new-nation.png)

**A new competition** starts as a copy of another one, of any country and of any season that has a file. For a league, say which division it goes under and how many clubs go up and down: the editor links the two.

![new competition](images/editor/07-new-competition.png)

## Sharing

A pack is one file with everything you choose. It names clubs by ID and by name, so it can work in another database too.

![make a pack](images/editor/10-make-a-pack.png)

![import](images/editor/09-import.png)

## Menus

The left side shows the menu as the game draws it. Drag the rows at the right.

![menus](images/editor/11-menus.png)

![menus europe](images/editor/12-menus-europe.png)

![menus england](images/editor/13-menus-england.png)

## A league, tab by tab

Identity, rules, clubs and money, table, calendar, stages, entrants, turnover, changes by year, ready-made options and the file itself.

![league identity](images/editor/14-league-identity.png)

![league rules](images/editor/15-league-rules.png)

![league table](images/editor/16-league-table.png)

![league screen](images/editor/17-league-screen.png)

![league calendar](images/editor/18-league-calendar.png)

![league stages](images/editor/19-league-stages.png)

![league entrants](images/editor/20-league-entrants.png)

![league turnover](images/editor/21-league-turnover.png)

![league years](images/editor/22-league-years.png)

![league presets](images/editor/23-league-presets.png)

![league file](images/editor/24-league-file.png)

## A cup, tab by tab

The stages are drawn as a diagram: drag a place onto another to change who meets whom.

![cup identity](images/editor/25-cup-identity.png)

![cup rules](images/editor/26-cup-rules.png)

![cup table](images/editor/27-cup-table.png)

![cup calendar](images/editor/28-cup-calendar.png)

![cup stages](images/editor/29-cup-stages.png)

![cup entrants](images/editor/30-cup-entrants.png)

![cup presets](images/editor/31-cup-presets.png)

![cup file](images/editor/32-cup-file.png)

## A nation, tab by tab

Season dates, transfer windows and loans, foreigners and bench, cards and bans, awards, menu.

The **bench and the substitutions** of the Squad page hold in every competition of the country, except the ones with numbers of their own. Those are listed there, with a button that makes them follow the country. On the **Rules** page of a competition you choose between "The same as the country" and a number.

![nation identity](images/editor/33-nation-identity.png)

![nation season](images/editor/34-nation-season.png)

![nation transfers](images/editor/35-nation-transfers.png)

![nation squad](images/editor/36-nation-squad.png)

![nation discipline](images/editor/37-nation-discipline.png)

![nation awards](images/editor/38-nation-awards.png)

![nation menu](images/editor/39-nation-menu.png)

![nation years](images/editor/40-nation-years.png)

![nation presets](images/editor/41-nation-presets.png)

![nation file](images/editor/42-nation-file.png)

## General rules

Cards in matches between nations, groups of nations, registration of players, currencies.

![general discipline](images/editor/43-general-discipline.png)

![general nations](images/editor/44-general-nations.png)

![general money](images/editor/45-general-money.png)

![general menus](images/editor/46-general-menus.png)

![general presets](images/editor/47-general-presets.png)

![general file](images/editor/48-general-file.png)

## Another database

When a database gives competitions other names, this page says what the game took each one for, and lets you correct it.

![database](images/editor/49-database.png)

## Dark mode

The same editor with the moon at the top right.

![dark home](images/editor-dark/01-home.png)

![dark catalogue competition](images/editor-dark/04-catalogue-competition.png)

![dark league screen](images/editor-dark/17-league-screen.png)

![dark league calendar](images/editor-dark/18-league-calendar.png)

![dark cup stages](images/editor-dark/29-cup-stages.png)
