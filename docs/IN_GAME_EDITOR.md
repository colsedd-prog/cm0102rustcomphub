# The editor in the game


It changes players, staff and clubs with the career open, on the game's own screens. It is turned on in the **Game Settings** box, in the last row, **Editor: No / Yes**. It comes turned off and is of this computer (it goes in `options.cfg`, as `editor`), not of a career. Turned off, its button is nowhere and nothing of the game changes; whoever had his attributes frozen stays so.

## How to use it

1. On the screen of a person or of a club, click **Edit**, at the top. **Edit this screen** turns the numbers into fields; **All his data** opens the pages with what no screen shows.
2. Click a field and type. **Enter** or **Tab** goes to the next one, the arrows up and down too, and **Esc** leaves the field. What is chosen from a list opens with a click.
3. What changed is green, with the old value beside it when there is room. Nothing counts before **Confirm**; **Cancel** throws everything away. With something waiting, the game does not leave the screen before one of the two.

The button is grey during matches and in network games.

### A player

The pages with everything: **Attributes** (the 31 of the screen and the feet), **Ability** (current and potential, reputations, hidden ones, character, positions and sides), **Person** (names, birth, nationalities, caps and goals, the clubs and people he likes or not), **Contract** (wages, end, squad status, shirt, clause and fee, bonuses) and **Condition** (condition, morale, injury, bans, unhappiness).

The menu also heals the injury, lifts the bans, puts the condition at 100%, the morale at its best, clears the unhappiness, freezes the attributes and calls off the retirement.

### Staff and directors

The attributes of the job, the coaching style, the formation and the style of play, the ability and the reputations, the character, the personal data and the contract. Managers and directors have no contract in the game.

### The squad

Each view of the **View** button becomes a sheet: Attributes (the five groups of the game and **Hidden**, always with the two abilities), Contract, Selection, Other and the traditional one, with the column of the order that was chosen. **Tab** goes to the side and **Enter** to the player below.

- The square at the left marks a player, and the one at the top marks all of them. **Marked players** does at once what a player's menu does.
- A click on the **title of a column** opens a box that adds, takes or makes the value the same for the marked (or for everybody, with nobody marked), with how each one would be.
- A click on a **name** opens the player in edition too; **Back to the squad** keeps the draft.
- **Bring a player** looks for somebody by the name and brings him to the club.
- Who is at the club on loan has the terms of the loan in the Contract view, to be read alone: his contract is with another club, and is edited on his own screen.

### A club

In **Finances & Info**, the **View** button has the pages in edition: **The club** (reputation, status, training ground, attendances, the confidence of the board and of the fans, rivals, favourite and disliked people), **Ground and kits**, **Finances** (the balance and the transfer funds), **Income** and **Expenditure** (each entry).

### Moves

**Move to another club** (for a price or for free), **Loan out**, **End the loan** and **Release** count at once, through the game's own routines: squads, contract, shirt, the money of both clubs, records and news. Nobody is asked: not the clubs, not the player, not the transfer window nor the limit of foreigners. Somebody of the staff changes jobs too, and may become the manager of a club of the computer. A player signed for a second team or a youth team has his contract with the club, as the game has it.

What the game could not take is refused, with the reason: a club with 50 players or of no country, the club of a human manager, a loan of who has already signed for another club, a contract to be ended of who is only on loan.

## Undoing

**Undo the last edit** takes back the last Confirm, even after saving and loading, and **Edit history** shows the last 300. The moves, the loans and the releases are in the list and cannot be undone. What changed in a contract goes back only while the contract is the same one. Of a balance, of the caps and of the goals what was typed is taken off, and what happened since then stays; an entry of the books goes back in the same month. When a part can no longer be undone, the game says so.

## Good to know

- **The attributes even out with time.** Three days a year the game levels the attributes of each player around his ability. One or two that were changed hardly move; all of them at 20 with an ability of 100 go back near it. To keep what was typed there is **Freeze the attributes**, which also stops the growth and the decline of the age.
- **The staff of the clubs are frozen by themselves** when their attributes are edited: without it the game levels them every day.
- **The morale** changes with the next match, as always.
- **The transfer funds** are worked out by the game, with a floor and a ceiling for each club; the editor gets to the amount with the extra funds of the board, which the game has already. They last until the board sets the expectations of a season again, or the club changes its manager, and count as the money the board gives when a manager asks for it: it does not give it twice.
- **A name the database does not have yet** takes a place in its tables, which the game leaves free on each load with the editor on. Turned on in the middle of a career, it asks for a save and a load before the first new name; a name somebody else has is always taken.
- **Clubs without books** (those out of the leagues that were selected) have their balance pulled near zero every day. The page says so.
- Left out: the division of a club, results, making people or clubs, the name of a club (the game knows some of them by it) and the market value, which the game works out again every day.
