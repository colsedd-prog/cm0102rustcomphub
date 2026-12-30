# Competition files: the format

The JSON of the competitions and of the nations. The editor writes it for you; this page is for whoever wants to write it by hand or make a tool.

## 1. Files

| File | What it is |
|---|---|
| `competition` | one competition: league, cup, groups, super cup, continental, international |
| `nation` | a nation's rules: roles, season, transfers, squad, discipline, banned dates |
| `world` | what belongs to no nation (`world.json`, with the `id` `world`): the discipline of FIFA and of the confederations (§8.4), the database's other names (`names`, §2), the menus between nations (`menus`, §8.5), the groups of nations (`nation_groups`, §8.7) and the rules of the world (§8.8); the rest of the file records what the code has, and the engine does not read it yet |
| `pack` | a set to import at once: several `competition` and `nation` files, and the presets |

Every file starts with the header:

```json
{ "format": "cm0102-central", "version": 2, "kind": "competition", "id": "bra_serie_a", "source": "Brazil, 2026" }
```

`version` is 2; without it, it is taken as 2, with a warning. The `id` is stable and unique: `eng_prm`, `bra_serie_a`.

A file of the player's may hold only what it changes: the rest comes from the original library (§4). A `pack` carries the files in `files` and the competitions turned off in `inactive` (§11):

```json
{ "format": "cm0102-central", "version": 2, "kind": "pack", "id": "meu_brasil",
  "inactive": ["bra_reg_rio"],
  "files": [ { "format": "cm0102-central", "version": 2, "kind": "competition", "id": "bra_nat_first",
               "rules": { "points_win": 2 } } ] }
```

In the `central\` folder, `<id>.json`, `nation_<id>.json` and packs are read; a single file goes over a pack's and, of two packs, the first by the order of their names holds. The game does not read the folders inside it.

## 2. References

Where a file cites another competition, nation or club, these forms apply, from the most readable to the rawest:

- `"bra_serie_b"`: the `id` of another hub file;
- `{ "db": "Brazilian National Second Division" }`: the name in the database (case-insensitive, as the game), for what has no file;
- `{ "role": "nation.main_cup" }`: a role (§5);
- `{ "exe": "0x9cf9e0" }`: the exe variable (only in the `exe` block, the bridge to the original routines).

**Value by competition:** where a nation's rule changes with the competition, the value is an object with the `id` of each competition, `"reserve"` (the reserve matches) and `"default"` (every other one): `{ "spa_first": 4, "reserve": null, "default": 3 }`. A competition the database lacks is left out. A list of competitions takes the `id` and `{ "db": name }`.

**Clubs by ID, with the name as a check**: a club is cited as `{ "id": 4586, "name": "Grêmio Foot-Ball Porto-Alegrense" }`. On load (and in the validator):

1. the ID holds when the club of that ID has one of the reference's names, as its full name, its short name or its English name (the one of `eng.lng`), whatever the case and the words that only say it is a club ("Burnley" and "Burnley FC", "Al Ain" and "Al-Ain FC");
2. if none matches, or the ID does not exist, the names are searched, in the order they are in (another database: CM's ID is the club's position in `club.dat` and changes from database to database);
3. if the database has none of the names, it is a validator error.

**The exe's other names:** the exe looks each fixed club up by a list of names, in order (Grêmio is `Gremio Foot Ball Porto Alegre`, `Grêmio Foot Ball Porto-Alegrense`, `Grêmio Foot-Ball Porto-Alegrense`); the reference carries the others in `"aliases"`, and the first the database has holds. A nation written by its name alone answers to any of the names the exe has for it: `China` is `China PR` in the original database.

**A database that gave its rows other names**: the game finds each competition, award, nation and club it knows by a fixed name of the exe, and the library by the same name. For a database that renamed them, the player's `world` file (in the `central` folder, or in a pack) says the name each one has there:

```json
{ "format": "cm0102-central", "version": 2, "kind": "world", "id": "world",
  "names": {
    "competitions": { "English First Division": "Second Tier", "English Second Division": ["Third Tier", "Tier 3"] },
    "awards": { "World Footballer of the Year": "World Player Award" },
    "nations": {}, "clubs": {} } }
```

On the left is the name the game or a file looks for; on the right, the database's, or several, and the first it has holds. The row answers to both names from then on, whatever the case, everywhere: for the fixed keys of the exe, for `identity.db`, `db_aliases` and `{ "db": ... }` of any file, in the game, in the validator, in `hub` and in the editor (`other_names`, in `central-base/src/database.rs`). The game's own name has the preference when the database has it. A `null` on the right says that the database does not have that competition: the game goes on without it and does not look for it by its place (§10.1). The `names` go into the save with the other files. One `world` file alone holds, the first.

What still has no row does not exist in the career: the game goes on without it and `ddraw.log` says how many there are and which. Without `names`, a database that lacks more than 20 gives one single message, which says that it needs its pack, instead of a box for each name.

**No ID is valid:** the original library is by name, as the exe, and so it fits any database that uses one of the names. The ID comes in when a pack is made on a database (the editor, or `hub ids`, §10). A name repeated in the database: the club of the competition's nation or continent holds; still repeated, the first, with a warning. `hub ids`, `hub export` and `hub import` do not choose in that case: they leave the reference as it is and list the clubs of that name, each with its ID.

**Participants from the right place**: in a national competition, only clubs of that nation; in a continental one (`identity.confederation`), only clubs of that continent; in a world one (`fifa`), any. A guest carries `"guest": true` (the Welsh clubs of the English league in the Welsh cup); without it, it is an error.

## 3. The competition

```json
{
  "format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_prm",
  "identity":    { "db": "English Premier Division", "nation": "eng", "roles": ["nation.top_league"] },
  "class":       { "type": "league", "modes": { "turnover": "pyramid_chain" } },
  "constructor": { "discipline": 9, "importance": 20, "stages": 0, "ground_capacity": 10000, "ground_seated": 10000 },
  "rules":       { "legs": 2, "points_win": 3, "points_draw": 1, "tiebreaks": ["goal_difference", "goals_for", "wins"],
                   "promotion": { "direct": 0, "playoff_up": 0, "playoff_down": 0, "relegated": 3 },
                   "league_above": null, "league_below": "eng_first",
                   "match_category": 2, "club_type": 1, "bench": 5, "subs": 3, "fixed_numbers": 2,
                   "bits": 3, "word_ab": 0, "word_db": 0, "tiebreak_matches": 0 },
  "table":       { "clubs": 20, "division": "eng_prm", "prize_share": 250000, "prize_mode": 1, "tv": 12000000 },
  "calendar":    { "rounds": [ { "date": "19/08", "year": 0, "weekday": "sat", "slot": "afternoon", "tv": [] } ],
                   "christmas": { "reference": 17, "adjust": 13, "cases": { "0": [], "default": [] } },
                   "after_christmas": [] },
  "stages":      [],
  "entrants":    [],
  "turnover":    { "steps": ["chain", "caps", "restart"], "swaps": [["eng_prm", "eng_first"]] },
  "exe":         { "vtable": "0x969d1c", "id": "0x9cf5bc", "constructor": "0x573380" },
  "variants":    [ { "until": 1999, "table": { "tv": 5000000 } } ],
  "presets":     []
}
```

### 3.1 The blocks

| Block | What it holds |
|---|---|
| `identity` | the database name, the nation, the roles the competition plays |
| `class` | the type (`league`, `cup`, `group_cup`, `super_cup`, `continental`, `international`) and the **modes** (§6) |
| `constructor` | discipline, importance, number of stages, ground requirement |
| `rules` | legs, points, tiebreaks, the four up/down bands, league above and below, match category, bench, substitutions, fixed numbers, and the engine's words of bits (`bits`, `word_ab`, `word_db`), still raw |
| `table` | number of clubs (the competition's, or each group's with `"clubs_per": "group"`; `null` = the code counts them), where they come from, the prize share per position, the fund (`prize_fund`), TV, the prize per match (`match_prize`), the name of the main table (`label`) |
| `calendar` | the rounds (date, relative year, weekday, slot, TV bands) and Christmas by case; or by number of legs (`by_legs`), by segments (`segments`) or by stage (`by_stage`) |
| `stages` | the stages: league (the `League_Stage`'s 22 parameters), groups, knockout, play-off, final (§3.2) |
| `entrants` | who enters and from where (§3.3) |
| `turnover` | the season turnover: steps, swaps, promotions, caps, restarts, the bottom of the pyramid |
| `exe` | the bridge to the original exe: `id` is the address of the fixed key, by which the engine finds the competition in the database (the game resolves it by name when it loads the database); the vtable and the routines are for whoever studies it |
| `variants` | the rules that change with the year (§4) |
| `presets` | named sets of values (§7) |
| `by_data` | only in the original's library: the shape the hub plays, when the one of its code is another (the competitions of national teams, §3.7). It goes under the player's file that has `"engine": "data"`; without it nobody reads it |
| `groups` | how the groups are built: count, pots, sizes, region, derbies, fixed seeds |
| `end` | the close: the stage that gives the champion, the 3rd place, the clubs that change competition, what is kept and restarted |
| `keep_final_table` | `true`: the final order of each edition stays in the career, for whoever takes places from it (§3.3) |
| `teams` | `"youth"`: the clubs play it with their youth teams (§3.3) |
| `ranking` | the ranking of clubs the competition puts clubs in order by: the list, with the points, or the competition that has it (§3.3) |
| `squad` | the limit by age of the competition (`age_rule`, §3.5) |
| `new_competition` | the competition the database lacks, or the names to be shown for one it has (§3.8) |
| `entrants_rules` | a cup's entry passes (divisions, placed, Europeans, cap) |
| `playoff` | the stand-alone play-off (pairings, rounds) |
| `optional`, `needs` | `true`: the competition can be turned off by the player (the state leagues); `needs` lists the ones without which it is not held; see §11 |
| `hosts` | the hosts (bids, editions): §3.7 |
| `modes_params` | the modes' parameters (§6) |
| `by_club_count` | what changes with the number of clubs (the Irish league) |
| `notes`, `extra` | the generator's notes; what has no field yet, with the original name (the game does not read it) |
| `status` | `"complete"` or the list of what is missing |

TV (`table.tv`) is one amount per club, or one per division the club came from (`{ "eng_prm": 5877777, "eng_first": 4100000 }`). `"name_only": true` in `class` marks a competition that is only a name (the French CFA and lower division: no routine creates them).

In `identity`: `db` (the name in the database), `db_aliases` (the other names the exe accepts for the same key, in the order it searches: Holland is `Dutch KPN-Telecompetition`, then `Dutch Premier Division`), `key` (the exe's fixed key), `tier` (the division), `nation`, `confederation` and `roles`.

**Everything explicit** (decision 6): the file writes every field, even what the original leaves at the default (the Premier's bench, `Cup::Cup`'s default); the default is read once from the exe by the tool that generates the original files. What the code works out as it goes is `null` or a text (`"teams": null`, `"home": "drawn"`), and the hub leaves it alone.

**Bench and substitutions:** `bench` (substitutes named) and `subs` (substitutions allowed) hold for every match of the competition; `final_bench` and `final_subs`, only for the final (all its matches). A stage may have its own (`bench` and `subs` inside it, in `stages`). The first one the file says holds: the final's, the stage's, the competition's. Each goes from 0 to 9. Null, `"parent"` or absent: it says nothing. In `rules`, `"nation"` is the number of the country (`squad.subs_named` and `squad.subs_used`, §8.3); a competition of the original that has the same number as its country says it without writing it, so a change of the country's goes to all of them, and one that writes a number, even the original's, keeps it.

**Tiebreaks:** `wins`, `goal_difference`, `goals_for`, `head_to_head`, `away_goals`, `stored_order` (the engine's codes 1 to 6, correctly named: 3 is wins, 4 is head-to-head). The game holds up to four. In a competition played from the file (§3.5) the list has as many as the regulations ask for, in this order, and these too:

- `goals_against`: fewest goals conceded;
- `away_wins`, `away_goal_difference`, `away_goals_against` (fewest goals conceded), `home_goal_difference`, `home_goals`: of the matches away from home alone, or of the ones at home;
- `head_to_head_away_goals`: the goals away from home in the matches between the clubs still level (`head_to_head` counts their points already and, when the list has the goal difference, the goals or the wins, the ones of those matches too);
- `opponents_points`, `opponents_goal_difference`, `opponents_goals`: what the opponents a club met add up to in the same table, for one where the clubs do not all meet (`opponents`, §3.2), as the Champions League's;
- `rounding`: in a stage that brings half of the points (`carry`), the points without the rounding: who got half a point (`"half"`) comes after who did not, and who lost it (`"half_down"`) before;
- `place_before`: the place in the table before, the last one the club played in before this one;
- `fewest_cards`: fewest cards, a red one worth three yellow ones; `{ "by": "fewest_cards", "yellow": 1, "red": 4 }` gives other weights;
- `fewest_reds` and `fewest_yellows`: fewest red cards, fewest yellow cards;
- `ranking`: the better placed in the competition's ranking (§3.3), the last criterion of UEFA and of FIFA;
- `lots`: the drawing of lots. Each club has its number in each season of the competition, the same whenever the table is put in order.

The cards are the ones of the matches of that table (the group's, in a group), and two yellow ones in a match count as a red one. The order of Brazil's federation: `["wins", "goal_difference", "goals_for", "head_to_head", "fewest_reds", "fewest_yellows", "lots"]`. The engine's final tiebreak (ground id, then club id) is not a member of the file: it is not editable.

**Three clubs or more level** (`tiebreaks_three`, beside `tiebreaks`, in `rules` or in the stage): the list that holds when three clubs or more have the same points. When one of its tie-breaks leaves only two of them level, `tiebreaks` holds for the two, from its beginning. Brazil's head-to-head, which is only between two clubs, is in `tiebreaks` and not in `tiebreaks_three`; in Venezuela, with three or more, it comes first:

```json
"tiebreaks": ["wins", "goal_difference", "goals_for", "head_to_head", "fewest_reds", "fewest_yellows", "lots"],
"tiebreaks_three": ["wins", "goal_difference", "goals_for", "fewest_reds", "fewest_yellows", "lots"]
```

With `tiebreaks_three`, with `head_to_head_away_goals` or with one of the `opponents_`, the head-to-head is of the matches among the clubs still level when its turn comes; without any of them, it is among all the ones with the same points, as in the game. Between clubs of different groups (the best runner-up) the head-to-head and the opponents do not count.

**Easter:** the date of a round, of a league or of a knockout (the match and the draw), may be counted from the Easter Sunday of that year: `"easter"`, `"easter-2"` (Good Friday), `"easter+1"`, `"easter+39"`. The rounds of a league are put in the order of their days each season. Two marks serve the fixed rounds of a league that change because of it, when the day of the round is less than four days from the Sunday:

- `"at_easter": ["easter-2", "easter+1"]`: the round is played on these days, one round on each (with one day, it moves to it).
- `"only_at_easter": true`: the round is there only in the seasons in which that happens.

```json
"rounds": [ { "date": "04/04", "year": 1, "weekday": "sat", "slot": "afternoon", "tv": [], "at_easter": [ "easter-2", "easter+1" ] },
            { "date": "easter+1", "year": 1, "weekday": null, "slot": "evening", "tv": [] } ]
```

The validator counts the rounds of every season, for Easter changes how many there are.

### 3.2 The stages

Each stage is an object with `type`, `stage` and its parameters. `stage` is the stage's number in the engine: −1 is the competition's own table; `[-1, 6]` are the groups from the first to the last; a longer list names each one, when they do not run on. The stages whose number depends on the edition (the African and European World Cup qualifiers, the Euro qualifiers) say no `stage` and are found by their type.

- `league`: the `League_Stage`'s parameters (`clubs`, `legs`, `points_win`, `points_draw`, `tiebreaks`, `places`, `bench`, `subs`, `prize_fund`, `label`...); `"parent"` is the competition's value;
- `groups`: `count` groups of `size` clubs, `qualify` go through, with the best seconds (`best_runners_up`) and thirds (`best_thirds`), who between national teams have the mark of a play-off until all the groups are over; the points rules as a league's. Among groups of different sizes, `"best_against": 4` compares the ones in the same place only by their matches against the first four of their group; it asks for `head_to_head` among the `tiebreaks`, be it the last. The other way is to compare them by the match (`"best_by": "average"`, in the stage that takes them). The engine counts the groups by the numbers of `stage`, and takes the size of each from the list when `size` is one: the three have to say the same number, and the editor sets them when `count` changes;
- `knockout`, `playoff`, `final`: the rounds of the table below.

**A table that splits into groups** when the regular season is over (title and relegation, as in Austria) is some `league` stages with the same `phase` (1), their `sides` by the places of the table, `"decides": "places"` and the bands (`places`) of each one; the league's `rules.promotion` has zeros, and its `rules.bits` goes without the 1 (the leader of the table is not the champion). The editor makes all of it at once, with the dates, with the button "Split the table into groups" of the page of the stages. An example: `exemplos/austria_modern.json`.

**A stage's rounds** come from one of these: `rounds` (the same for every group), `rounds_by_group` (a list per group), `rounds_by_group_half` (one for each half of the groups) or `rounds_from_main` (`[1, 11]`: that stretch of the main calendar). `group_matches` gives, group by group, the TV matches of each round.

**The knockout round:**

| Member | What it is |
|---|---|
| `draw`, `match` | the date of the draw and of the match (`date`, `year`, `weekday`; the match also `slot`) |
| `home` | the ground: the number of the original, a word of the list below, or `"drawn"`, which the code draws |
| `venue` | one stadium, by its name in the database: `{"stadium": "Wembley"}`; it holds in place of `home` |
| `name` | the number of the round's name. The match for the third place is 140 in a knockout, for who lost the semi-finals (the game has it after the final, wherever it is in the list), and 310 in a stage of its own; 140 there is taken as 310 |
| `bits` | four numbers: the rules of the draw, of the 1st match, of the 2nd and of the 3rd |
| `match_category` | the match category |
| `teams` | teams, ties, who enters in this round, the place of the first to enter; `null` = the code counts them |
| `pairing` | extra matches, matches per tie, days between them |
| `prizes` | per match, to the winner, to the loser; −1 = a share of the fund: the stage's own (`prize_fund`) or, in the knockout a cup begins with, `table.prize_fund`. A stage after groups without a `prize_fund` of its own pays nothing: so does the original's code, which never pays the fund of its cups with groups |
| `regions` | the draw by region: `{ "latitude": 4 }` cuts the clubs of the round into four parts by the map, from south to north, with as many ties in each (the city is the one of the ground), and draws each part by itself; `{ "latitude": 2, "longitude": 3 }` cuts each half into three, from west to east. When the parts are not equal, a list says the ties of each: `{ "latitude": [18, 14] }` are 18 in the south and 14 in the north (in the same proportion when the database has fewer clubs). When the draw goes by the classes (0x400) the stronger half of each region meets the other; when it keeps the nations apart (the 4 of the draw rules), two of one do not meet, while there is a way. When a replay of the round before is still to be played the draw waits for it, up to two days before the matches. For any round of a cup or of a knockout the hub plays (for the first round of a stage, with `"first_round": "draw"`) |
| `wipe_bookings` | `true`: the bookings of the clubs that reach this round count no more (§8.4) |
| `match_days` | up to eight slots with a date of their own (with bit 0x100) |

**The ground** (the `home` of a round, the `venue` of one of the `match_days`, the `value` of a league round) is a number of the original or one of these words:

| Word | The ground |
|---|---|
| `home` | the home side's |
| `host` | the one of the group's host: in a table, of its first club in the order of the draw (groups each held in one town); in a tie, the one where its first club had its group. The club the ground belongs to is the home side; for the others it is neutral. The matches of such a competition may be at one ground on one day, one after the other; at any other ground the game puts one a day |
| `national_stadium` | the national stadium |
| `neutral`, `neutral_50k` | a neutral ground of the nation; one of 50,000 places |
| `largest`, `largest_2` ... `largest_9` | the largest ground of the nation but the national stadium, the 2nd largest and so on, free on the day |
| `none` | none: the `match_days` say |

The `venue` of the round (of a cup or of a league) is one stadium, by its name in the database (`aliases`: other names). With `rounds_by_group`, each group may have its own. A stadium the database does not have becomes a neutral ground, and the log says so. With its town (`town`) it is made when a career begins: `{"stadium": "Pacaembu", "town": "São Paulo", "capacity": 26000}` (`capacity`: its places; without it, 5,000). The country is the competition's or the one `nation` says, by its file or by its name in the database; in a competition between countries, without it, it is the town's, when the database has only one of that name: `{"stadium": "Allianz Arena", "town": "München", "capacity": 75000}`. The names of the town and of the stadium are the database's in English, in any language of the game. A town the country does not have is made too, where the capital is.

The bits of a match: 0x1 penalties, 0x2 extra time, 0x20 the 35-yard shoot-out, 0x4 no away goals, 0x4000 away goals only after extra time, 0x10 the best of three matches, 0x2000 a series by points (3 a win, 1 a draw, with a third match when no side wins both), 0x800 the better placed goes through when level (the smaller class in the draw: in a play-off, the place in the table; with 0x2, after the extra time) and 0x1000 the away side (with extra time, when it ends level too), 0x100 fixed dates, 0x200 and 0x400 a fixed bracket and a seeded draw. The last match allowed needs 0x1, 0x20, 0x800 or 0x1000: without one, a draw has no winner.

**The sides** (`sides`) say who plays, two by two. The first of each pair hosts the first match, unless the class says otherwise (`seeds`, below). The ties stay as they are in the list; to draw them, `"first_round": "draw"` (when the stage is made) or `"draw_day"` (on the day of the draw). Only a stage the file leaves whole as the original's is drawn where the original draws. Stages count from 0, and groups and places from 1:

| Side | Who it is |
|---|---|
| `L:3` | the 3rd of the table's list, in the order the clubs entered |
| `-1:3` | the 3rd of the main table |
| `a:3` | the 3rd of the final table of the season played |
| `g2:1` | the 1st of group 2 |
| `0:2` or `e0:2` | the 2nd of the table of stage 0 |
| `3:v`, `3:p` | the winners and the losers of stage 3, a knockout; `3:v2` is only the 2nd of them |
| `s2:1`, `a2:1` | the best of the groups' seconds, by the main table or by the share of points won; `s2:1@27-32` looks only at the groups that are stages 27 to 32 |
| `rank:3` | the 3rd of those who came through the groups, by points |
| `draw:0` | the first group of the draw, whole |
| `Q:1`, `R:1` | the 1st of the stage's `qualified` list, and the 1st of its `order` list |
| `campeao:ID`, `vice:ID`, `terceiro:ID` | the champion, the runner-up and the 3rd of a competition; `campeao:ID@8` holds only if that club is among the first 8 of the table |
| `ID:1` | the 1st of another competition's table |

In the file of a competition the hub plays (§3.4), a side is written with these words, which the engine and the validator read in the same place (`central-base/src/sides.rs`):

| Side | Who it is |
|---|---|
| `table:3`, `table:playoff_up:1` | the 3rd of the season's own table; the 1st of its clubs in a band (`champion`, `direct`, `playoff_up`, `playoff_down`, `relegated`). In a group of a cup, `direct` are the ones that go on; in a knockout, `stage:9:champion:4` is the 4th winner of its last round, and nobody when it has only three ties |
| `stage:0:2`, `stage:0:relegated:1` | the 2nd of a stage, by its place in `stages` from 0 (of a knockout, the winners and then the losers of the last round); the 1st of a band of it |
| `thirds:2` | the third that the table of the regulations puts in its 2nd place (`thirds`, in the same stage, below) |
| `best:2:1`, `best:1-2:3` | the best of the groups' seconds; the 3rd of all the firsts and seconds |
| `group:2:1`, `stage:4:group:2:1` | the 1st of the 2nd group inside the season's own table, or inside a stage's (`opponents`, below) |
| `entrant:5` | the 5th club that entered a cup with groups, in the order of the `deal`, or a cup with stages after its own knockout, in the order of the list (§3.5) |
| `nor_prm:12`, `nor_prm:playoff_down:1`, `pol_first:stage:2:5` | the same, of another competition. The stage waits for the place to be decided there: the table of the season, the stage named and the tables that settle the places (`"decides": "places"`). So it is with the ones a side has in a list: `first_of` and `without`, and the `places` of a source (`{ "from": "wel_fa_cup", "places": ["wel_fa_cup:1"] }`) |

**What else the engine reads of a stage it plays:**

| Member | What it says |
|---|---|
| `stage` −1 | the season's own table is the first group of this item; the others come with it |
| `groups`, `size` | how many groups, or who is in each one; how many clubs each has: a number, or a list with one for each group |
| `phase` | when it is made: 0 with the season's table, each number after it when all before is over. The stages are made in the order of `stage`: one of an earlier `phase` has the lower number. A table of a stretch of the season (`rounds_from_main`) needs none: its first result makes it. Two stages with the same dates are played side by side only with the same number (the editor puts it); without it the second waits for the first to be over, and its matches are put off |
| `after` | made as soon as these stages are over, by their numbers |
| `decides` | what is at stake: `title`, `final` (a half of the season whose winner goes to the final), `promotion`, `relegation` (staying in the division) or `places` (the season's final places). The stages with `places` are the season's last tables: the league's own only says who goes to each of them, with no champion and nobody relegated. With no `places` of their own, the first of them has the upper bands of the league (`rules.promotion`: `direct`, `playoff_up`), and the last one the lower ones. The champion is the first of the first of them, unless that place is only one of a play-off (`playoff_up` without `direct`). A table with `title` has one champion, its first, and its `places.direct` first ones go up (without `places.direct`, nobody). In a league whose own table gives a champion too, it makes two champions a season (Argentina's two halves) |
| `carry` | what the clubs bring from the table before: `"all"`, `"half"` of the points (rounded up) or `"half_down"`; or `"sum"`, every table of the season until then added up: a table with no matches of its own, over as soon as it is made |
| `winner` | what the winner of a stretch of the season (`rounds_from_main`) gets: `{"qualifies": "playoff_up"}` is a place in the promotion play-off. A club that has a place already leaves the stretch with no owner, and the table fills the play-off (the Belgian rule); with `"or_next": true` the stretch goes to the next one of its table (the Dutch rule) |
| `fill_to` | in the stage of the play-off: how many clubs it has in all, with the winners of the stretches; the ones missing come from the table, in its order. The sides are `table:playoff_up:1` and on, and `rules.promotion.playoff_up` stays 0 |
| `within_points` | the stage is played only when its two clubs are so many points apart in the table of the season, or fewer; otherwise nobody plays, and the better placed wins it: `"within_points": 4`. With `{"points": 14, "between": ["table:3", "table:4"]}` it is these two that are compared, for the whole stage. `0`: only between clubs level on points (the deciding match, below) |
| `level` | the stage is played only when its two clubs have the same points and not even the tie-breaks of the table tell them apart: `"all"`, every one but the lots; the name of one of them, up to it; `"points"`, the points alone. It goes beside `"within_points": 0`, or by itself (the deciding match, below) |
| `tie_matches` | the matches between level neighbours at the cuts of the table, when it ends (the deciding match, below) |
| `extra_time` | `"if_level"`: extra time, with the penalties after it, is only for two clubs with the same points in the table; of others the one with more points goes through a draw. It holds for the last match of each tie of the stage, in the place of what its `bits` say of a draw |
| `wipe_bookings` | `true`: the bookings of the clubs of the stage count no more once it is made (§8.4) |
| `bookings` | the table of bans by yellow cards of this stage alone: `{ "then": { "from": 3, "every": 3, "matches": 1 } }` (§8.4) |
| `best_by` | what puts the `best:...` of the sides of this stage in order. Without it, the points, the goal difference and the goals, or the points and the tie-breaks of the file, without the head-to-head, when it asks for more than the game has (§3.1); `"average"`, the same a match, for groups of different sizes; `"points"`, the points alone, then the order of the groups |
| `skip_if_same_winner` | `true`: no match when all the sides are one club (the final of who won both halves), or when only one side has a club. It wins the stage, with what it gives (the title, a promotion), and the ones that come after go on |
| `repeated` | `"next"`: a side that is a club already in the stage takes the next one of the same list |
| `records` | what goes into the careers of who wins the stage (`qualified`, §3.5); `"losers": false` leaves the league's clubs that lose in it out of the news |
| `made` | `false`: not played. A stage that is only in the calendar or, in a change by year (§4), one those seasons do not have |
| `prize_on_entry`, `coefficient` | what each club that reaches the stage gets: the money, and the points of its nation in UEFA's coefficient. The news of the money have the name of the stage (`label`, which `label_base` leaves free for this) |
| `opponents` | who meets whom, in a table where the clubs do not all meet (below) |

**A table where the clubs do not all meet** has `opponents`, in the stage or, for a league's own table, in `table`:

```
"games_per_club": 8, "opponents": { "pots": 4, "sort": "strength", "apart": ["nation"], "of_a_nation": 2 }
```

- `pots`: the clubs are in so many equal pots, and each one has the same number of matches against each pot, half of them at home. Here they are 8 matches, 2 against each pot, in one table. `games_per_club` (in `rules`, for a league) says how many matches each one has.
- `sort`: the order the pots are filled in (`class`, `reputation`, `ranking`, `strength`, `position`, `last_season`, `latitude`, `longitude`, `drawn`). Without it, the order the clubs come in. Who meets whom is drawn.
- `apart`: who does not meet. `nation`: two of one nation. `state`: of one state league, at any of its levels. `confederation`: of the same confederation, beyond as many as `most` says, the club itself counted (`{ "uefa": 2, "default": 1 }`). `group`: of the last table they were in. `of_a_nation`: how many opponents of one other nation. The rules hold while there is a way; when there is none, the log says it.
- `matrix`: how many matches against each pot, a line for each one: `{ "pots": 4, "matrix": [[3, 2, 2, 1], [2, 3, 1, 2], [2, 1, 3, 2], [1, 2, 2, 3]] }`. The matches of a club are the sum of its line.
- The clubs are an even number, and the pots have the same size. The matches are a multiple of the pots, and of twice the pots when a pot has an odd number of clubs. `legs` is 1. The calendar has a round for each match of a club.
- `guests`: the last so many clubs, in the order they come in, play all the others away. In a group of four with one guest: `"games_per_club": 3, "opponents": { "guests": 1 }`.
- The head-to-head breaks no tie: two clubs level on points may not have met.

**Groups inside one table** (`opponents` with `groups`): each club meets the ones of other groups, and the places count in each group.

```
"opponents": { "groups": 2, "sort": "reputation" }
```

- `groups`: in how many equal groups the clubs are. `against` says whom they meet: `other_groups` (the ones of all the other groups, which holds without it) or `next_group` (the ones of the group beside it: 1 and 2, 3 and 4). With `matrix`, so many matches against each group, its own too: `[[3, 4], [4, 3]]`. `games_per_club` is not needed.
- `twice`: `true`: each match is played again, after all the others, at the other club's ground. Two groups of five that meet home and away are `"opponents": { "groups": 2, "twice": true }`, with ten rounds in the calendar. It serves pots too.
- With `sort` the groups are drawn, one of the best to each (`drawn`: any of them); without it each group takes the clubs as they come: the 1st to group 1, the 2nd to group 2. The draw holds for the whole season and is kept in the save.
- The sides `group:1:3` and `stage:4:group:1:3` are the 3rd of group 1, in the order of the table; `best:2:1`, the best of the seconds (`best_by`).
- For the screens to show the groups, a stage right after the table: `{ "type": "groups", "stage": [0, 1], "count": 2, "display_only": 1, "label_base": 1055, "places": { "direct": 4 }, "bits": 8 }`. It has no matches and no rounds; `places` says how many go through in each group, with the news. Who goes down is told by the table, or by a stage with matches.

- `sides` also takes a source of clubs, as in `entrants` (§3.3), and `{"drawn": [...]}`, whose lists are shuffled: one list dealt group after group, or pots that give one club to each group.
- **A place kept** is a side like this: `{ "first_of": ["stage:1:1", "table:6"], "without": ["table:1", "table:2"] }`, the first of these who has no place yet: neither in the stage, by another side of it, nor among the ones of `without`. With `"sides": ["table:3", "table:4", "table:5", <this one>]` the winner of the short tournament enters the promotion play-off; if he is among the three already, or went up directly, the place is the 6th's. It is also for a stage that changes with who won the ones before: `{ "first_of": ["stage:5:2", "stage:7:1", "stage:7:2"], "without": ["stage:5:1"] }` is who lost the final (stage 5) or, when one club won both halves and there was no final, the best of the table of the year (stage 7) who is not that club. And for a European play-off without who has a place already: `"without": ["wel_fa_cup:1"]`.
- In a `group_cup`, a stage that comes after groups and has no `sides` takes the ones that go through (`qualify`, `best_runners_up`, `best_thirds`) and, when it asks for more clubs, the ones that wait in the entry list. In a knockout the first ones meet the last ones, never of the same group, and the two of a group are in opposite halves; in another stage of groups, each group takes clubs of different groups. The editor and the validator count the same way. The rules the groups do not say (the original's continental cups have them in their code) are these: as many round robins as fit in their rounds, 3 points for a win and 1 for a draw, ties broken by goal difference and then by goals, and `qualify` from the places the next stages take.
- A stage without one of its sides takes the next club of the table; one that cannot be played is decided by the table, and the log says why (§3.6).
- **`deal`** (in the competition, beside `entrants`) says in which order the groups of a cup take the clubs, step by step: `[{ "sort": "reputation" }, { "entries": [1, 16], "shuffle_each": 8 }, { "pots": 4 }]`. Each step is for all the entrants, or for the ones from the first to the last of `entries`: `sort` (`class`, `reputation`, `ranking`, `strength`, `position`, `last_season`, `latitude`, `longitude`, `drawn`), `shuffle`, `shuffle_each` (so many at a time) or `pots` (so many groups, which take a club each in turn). Without it, the groups take them as they entered.
- **Who does not come together** (`apart`, and `most` for the confederations, as in `opponents`): `{ "pots": 8, "apart": ["nation"] }` in the `deal`, `"sides": { "drawn": [[...], [...]], "apart": ["nation", "group"] }` in the drawn groups of a stage, and in the `pots` of a knockout. The clubs change places with others of the same pot; when there is no way to keep all of them apart, the log says it.
- **In opposite halves of the bracket** (`halves`, with the same words): `"pots": [[...], [...]], "halves": ["group"], "apart": ["nation"]` draws the two that came from a group into different halves, and they only meet in the final; `apart` then holds inside each half. Of three or more of one nation, the split is as even as it can be. It is for the fixed bracket: 0x200 in the 1st match of every round.
- **The drawn ties** of a knockout: `"pots": [["table:1", "table:2"], ["table:3", "table:4"]]`, in the place of the `sides`. A club of the first pot meets one of the second and hosts the first match; with one pot alone, its clubs meet each other. With `"first_home": "drawn"` (here or with `sides`), who hosts the first match of each tie of the first round is drawn by lot; with `"every_round"`, in the later rounds too.
- **`seeds`** gives each club the class by which the home side and a tie are decided, the best one the smallest: a list of numbers, `"places"` (the place in the last table it played in, another competition's for a club that comes from it), `"places_campaign"` (the place in the group and, among those with the same place, its points: every winner before every runner-up) or `"campaign"` (the points of the whole competition so far, the knockouts' too, then the goal difference and the goals; the numbers are taken when the stage is made, so each round that uses them is a stage), or `"ranking"` (the ranking of clubs, §3.3; in the first stage of a cup too, whose clubs are the entrants). The campaign may leave stages out, by their numbers (−1 is the competition's table, or the rounds a cup begins with): `{ "by": "campaign", "without": [2] }` does not count stage 2, and to count only from a stage on `without` has all the ones before it. In the draw (the 1st number of `bits`), 0x8 puts the greater class at home in the first match (the best one decides at home), and 0x10 the smaller one (the best one at home in a single match); 0x800 sends the smaller one through when level. With `"places"` and with `"campaign"`, a club that comes from the league above goes before all the others.
- **The best against the worst**: `"cross": "places"`, `"cross": "campaign"` (or the object with `without`, as in `seeds`) or `"cross": "ranking"` puts the `sides` in order, as `seeds` does, and the first meets the last, the second the last but one, the better one named first, without a draw. Level ones keep the order of the `sides`. All of them play the first round of the stage. A bracket made again after each round is one stage for each: `"sides": ["table:3", "table:4", "stage:0:1", "stage:0:2"], "cross": "places"`.
- **The table of the best thirds** (`thirds`, in the stage that takes them). In the finals of national teams, whom each group winner meets depends on the groups the thirds that went through come from, and the regulations have a row for each case. Each row is a word with the letters of the groups (A is the first), in the order of the columns of the table, and column N is the side `thirds:N`. In the European finals the columns are the opponents of 1B, 1C, 1E and 1F:

  ```json
  "sides": [ "stage:0:1", "thirds:1", "stage:1:1", "thirds:2", "stage:3:1", "thirds:3", "stage:4:1", "thirds:4" ],
  "thirds": [ "ADBC", "AEBC", "AFBC", "DEAB", "DFAB", "EFBA", "EDCA", "FDCA", "EFCA", "EFDA", "EDBC", "FDCB", "FECB", "FEDB", "FEDC" ]
  ```

  `"ADBC"` holds when the thirds of A, B, C and D go through: the winner of B meets the one of A, the winner of C the one of D, the winner of E the one of B, and the winner of F the one of C. There is a row for each set of groups: 15 for four thirds of six groups, 495 for eight of twelve (the World Cup). Who goes through are the best of `best:3`. When there is no row for their groups (a database with fewer teams), they go by their results.
- **The fixed bracket** (1 v 8, 4 v 5, 2 v 7, 3 v 6) is the order of the `sides` with `"tree": true` and 0x200 in the 1st match of each round after the first; without it, the winners are drawn into the next round.
- **The best of three** is 0x10 in the 1st and in the 2nd match, both with penalties or a shoot-out (a draw would count for the away side), a `pairing` of two matches and a 4th number in `bits`: `"bits": [0, 560, 48, 33], "pairing": [0, 2, 4]`. The third one is a week after the second.
- **Two knockouts in a `group_cup`**: the last one gives the title. The ones before it, as a play-off of the places from 9 to 24, only say who goes on: `"places": { "direct": 8, "playoff_up": 16 }` in the table, the play-off (`table:9` to `table:24`) and then the round of 16, with `table:1` and `stage:0:1` (the winner of its first tie).
- **The places left.** When the sources find fewer clubs than the competition asks for (`table.clubs`, the entries of the knockout or the places of the groups), the best ones of the nation still out come in, by reputation. In a competition of a state (a state league, or a cup whose every source is of state leagues: by the `section`, the league, the places in it) only clubs of the same state come in, the ones of the divisions of its ladder; when they end it has fewer clubs, and with fewer than two it rests for the season, with a line in the log. In a competition between nations they are the best ones of its confederation (with `fifa`, of the world), first those of the nations with fewer than four clubs in it. When even so there are no clubs for every place of the groups (the host out of the qualifying competition, for one), the last of the biggest groups have one less, down to two.
- **A tie there is only when the table is close** (`within_points`). The play-out of the Italian Serie B (up to 4 points, with extra time only when they were level in the table): `{ "type": "knockout", "decides": "relegation", "sides": ["table:17", "table:16"], "seeds": "places", "within_points": 4, "extra_time": "if_level", "rounds": [...] }`. With more points between them, the 17th goes down without a match. A stage has one rule: two ties that do not depend on each other are two stages.
- **The deciding match** of a league, with other stages or without, is a stage with `"within_points": 0`: `{ "type": "knockout", "decides": "title", "sides": ["table:1", "table:2"], "within_points": 0, "rounds": [...] }`. Level on points, the two play for the title; otherwise the first is the champion without a match. The table of the league has no 1 in `rules.bits`, so as not to give the champion before. So too with `"decides": "relegation"` and `["table:17", "table:18"]` (the loser goes down; the others who do are in `rules.promotion.relegated`) and with `"promotion"`. Who the two are among three or more level clubs, the tie-breaks say. The points are the ones of the table where the two sides count their places: with `["stage:0:1", "stage:0:2"]`, of a stretch of the season (the deciding match of an Apertura; the final then asks for `stage:2:1`, the winner of this stage). With `"level": "all"` beside it, they play only when they are level on the tie-breaks of that table too.
- **The deciding match after every tie-break**, as in most countries, is a stage with `tie_matches` and a `level`, in the order it is played in (after the tables and before the play-off), with a number no other has:

```json
{ "type": "knockout", "stage": 9, "tie_matches": { "between": ["title", "promotion", "relegation"], "level": "all" }, "rounds": [...] }
```

  - **Who plays:** the two clubs on the sides of a cut of the table, when they have the same points and the same in all the `tiebreaks` but the lots (`"all"`), in all of them up to one (`"level": "head_to_head"`: the cards, which come after it, do not avoid the match), or only the same points (`"points"`). The winner has the upper place, and what it is worth the table says.
  - **The cuts** (`between`): `title` (the 1st and the 2nd), `champions_league` and `uefa_cup` (the places of the country), `promotion` (`direct`), `playoff_up`, `playoff_down`, `relegation`, or `"all"`, every neighbour. In a table that splits into groups each group has its own: the title is the first one's.
  - **Three or more level on everything:** the two on the sides of the cut play, in the order the table has them in (the lots', when the list has `lots`; if not, the database's); the others stay where they are. A club plays once: with two cuts in a row, the upper one.
  - **In the other seasons the stage is not there:** the league is as ever, with its champion and its relegated clubs known as soon as they are certain, the 1 in `rules.bits` and all who go down in `relegated`. Only when the table ends with such a pair do the clubs level on points stay without a mark until the last pair has played; the next stages wait, and so do the ones of other competitions that ask for a club of this one. Its date is before their first match.
  - Without `level`, `tie_matches` is the original's (Italy, Russia): `rules.tiebreak_matches` 1, on points alone, and in a league without other stages.
- **Several winners.** A knockout whose last round has more than one tie ends with a winner of each: `"teams": [8, 4, 8, 0]` in a single round are four places of a play-off. The sides `stage:9:1` to `stage:9:4` read them (`"uefa_q:stage:9:1"` of another competition), in the order the clubs entered.

### 3.3 Who enters

`entrants` is an ordered list of sources; the order decides which round each enters (as in the exe):

```json
"entrants": [
  { "from": "bra_nat_first", "positions": [1, 2, 3, 4], "round": 1 },
  { "from": { "role": "nation.main_cup" }, "winner": true },
  { "from": "conmebol_libertadores", "winner": true, "nation": "bra" },
  { "from": "bra_nat_first", "positions": [5], "round": "qualifying" },
  { "clubs": ["Palmeiras", "Cruzeiro"], "until": 2002 }
]
```

- **The continental slot stays in the continental competition** (decision 7): the Libertadores lists "1st to 4th of Série A", "Copa do Brasil winner"; the league only exposes positions. A repeated slot goes down to the next of the same source (`"repeat": "next_in_table"`).
- **Entrants coming from another competition belong to the receiving cup** (decision 8), even if today the code sits in the Série A file.
- What the hub reads of a source for a cup it plays from its file (`"engine": "data"`), in the order it acts. Anything else is left out, with a line in `ddraw.log`.

| Member | What it says |
|---|---|
| `from_year`, `until`, `if` | the years it holds, both included (in a year no source holds in, the competition has no edition); `"lower_divisions_loaded"`: only in a career with the nation's lower divisions; another source: only when it finds a club, and `{"not": ...}`, only when it finds none; `{"plays": "usa_mls"}`: only in a career that plays this competition (with `not` too) |
| `if_same_club` | another source, only when the one before found a club that was already in (the same one won both) |
| `from` | a competition, a list of them, `{"not": ...}` (all but these), `{"nation", "divisions"}` or `{"nation", "outside_divisions": true}` (no division the career plays); `"none"` among the divisions: the clubs without one. `nation` may be a list, and in its place `{"confederation": "uefa"}` (or a list) brings all of its nations |
| `nations` | the nations of the list, by their names in the database and in this order: their national teams (§3.7) or, in a competition of clubs, their clubs |
| `hosts` | `true`: the host nations of this edition (§3.7), in the same way; `{"of": "fifa_world_cup", "years": 2}`: the ones of another competition's edition, two years after this one |
| `rank`, `of`, `without` (in `from`) | the countries in some places of the ranking: `{"rank": [1, 4], "of": "uefa"}` are the first four. In UEFA by this season's coefficient; in the other confederations by the order of their countries in FIFA's ranking. `without`: the countries out of the count. A country needs no file in the hub |
| `positions` with `rank` | the places in the order of each country: the division, last season's place and the reputation; in a country with no league in the career, the reputation alone. Without `positions`, the first. Second teams are out of it |
| `role` with `rank` and `winner` | the winner of the competition with this role in each country (`nation.main_cup`), by the `roles` of the country's file; in a country the career does not play there is no winner (`repeat` says who takes the place) |
| `repeat` | who takes the place of a club that is already in, or that nobody has: `"runner_up"`, the runner-up of the same cup; `"next_in_table"`, the next in the country's order (in a cup between nations, of the country of its winner); in a list, the first way that finds somebody |
| `clubs` | clubs by name, in the file's order; with `from` too, only the ones it finds, in the database's order. `"group": 2` in a club puts it in the second group of the season, in a league in parallel tables and in a cup with groups |
| `places` | who is in these places of other competitions, in this order: `["uefa_x:1", "uefa_x:stage:3:1", "uefa_x:best:2:1"]`, in the words of the sides of a stage (§3.2). Without the name of the competition, of the last edition of this one (§3.7); in a source among the `sides` of a stage, of this season, as in any side (`stage:2:1`) |
| `winner`, `runner_up`, `third` | the club in that place of the last edition of `from`, if it passes the filters below. A champion the database has of a year the career has still to play does not count |
| `last_season`, `positions` | by last season's division; its places: `"all"`, `"..12"`, `"13..20"`, `"6.."` or a list (then in that order). Of a state league, of a cup or of one with `keep_final_table` they are the ones of its last final table, the champion and the runner-up first; of a cup, with groups or without, who went further comes before; before the first edition a state league gives its clubs by reputation |
| `came_from`, `section`, `continental` | last season's division, the group or section it plays in, this season's continental cup: a competition, a list, `"none"` or `{"not": ...}` |
| `continental` without `from`; `entry` | the clubs the game's own distribution of the year put in this cup (UEFA's three and the Libertadores), whatever their division; `entry` is only the ones of a round of it, counted as the game counts: in the Champions League, 1 the groups, 2, 3 and 4 the third, the second and the first qualifying round |
| `promoted`, `relegated` | the ones that changed division, from the first three places or from below them |
| `city` | the city of the club's ground: a name, a list, or the start of the name with `*` (`"Dubl*"`) |
| `exclude` | `"european"` (in a continental cup), `"b_teams"`, `"second_teams"` (a 2 in the short name), another source, or a list. The clubs of another source (`{"from": "uefa_cup", "winner": true}`, `{"nations": ["Russia"]}`) do not take the places left either |
| `read` | only the first N found, in the database's order |
| `order`, `shuffle_best` | `database`, `reverse`, `reputation`, `ranking` (below), `strength`, `position` (last season's), `worst` (the same, the last one first), `last_season` (its division, then its place) or `drawn`; then the 3 × N best shuffled (`true`: N is the count) |
| `count` or `max`; `fill_to` | how many of them; as many as the competition needs to have N (with no room, nobody is drawn) |
| `count_each` | N of each division of `from`; with `"order": "drawn"`, drawn one by one |
| `max_per_nation` | at most N clubs of each nation, with the ones already in |
| `pots_of`; `swaps` | each N in a row shuffled among themselves; N pairs of drawn places change clubs |
| `class`; `class_if` | the seed for the draw: a number, `"last_position"`, `"entry"` (the round the game's distribution gave it) or `{"drawn": N}` (0 to N − 1); another source, whose clubs among these have its own class |
| `round`; `one_drawn_to_round` | the round they wait for, needed from the third on; one of them, drawn, waits for that round |
| `in_front` | each one enters before everyone, not after |
| `mix`; `sort_by_class` | everyone in so far is shuffled; these places (`"1..20"`, `"all"`) are sorted by class, the highest first |

- A club enters once. In a cup with a `mark` (§3.5) the ones that another cup with a mark has this season do not enter either: the one set up first chooses first. Among the cups with a mark of one confederation the order is always that of the days of `dates.setup`: the one with the later day is not set up while another, whose day is up to thirty days earlier, still waits for a place. So the Sudamericana never chooses before the Libertadores. Two with the same day leave the order unsaid, and the validator warns. Places still empty at the end go to the best clubs of the nation, or of the state (§3.2), who enter first; when the rounds have no room for everyone, the least known of the first round stay out. The log says both.
- **A source with nobody** (the competition is turned off, or has no winner yet): `"fallback"` says where the entrant comes from: another competition, or `{ "nations": ["Brazil", "Italy"] }`, the first national team of the list that is not in it yet.
- **The clubs of a division:** `"by"` says the field of the club it is in, `"division"` or `"reserve_division"`, the one of the Brazilian state leagues. With `"by": "reserve_division"`, `positions` and `"order": "position"` go by the final places of the last state season, which the save keeps (§3.5), and `"last_season": true` has the clubs that have left the league since too: `{ "from": "bra_reg_sp", "by": "reserve_division", "order": "position", "count": 3 }`.
- **`"weighted": true`** beside `"order": "drawn"`: each club has a chance as large as its reputation.
- The modes `entrants` (but `champions_of`, which the sources say), `exemptions`, `regroup`, `sections` and `squads` (§6) are done only by the game's code of the cup: a cup played from its file goes without them, and the log says which. In place of `regroup` and `sections` its rounds say the regions they are drawn in (`regions`, §3.2).
- **What the hub refuses in a source:** the cups whose clubs only the game's code finds use words of their own, as `region`. In a cup the hub plays the log says that they are not understood, and the clubs come without them; the places left over go to the best clubs of the nation.
- **A competition of youth teams** (`"teams": "youth"`, at the top of the file): the clubs the file cites and the ones its sources find play it with their youth teams. It does not hold in a division (a league, or a cup that is a level of the ladder), which is always of the clubs themselves.

```json
"teams": "youth",
"squad": { "age_rule": { "age": 21, "by": "year", "over": 0 } },
"entrants": [
  { "clubs": [ "Fortaleza", { "name": "Votuporanguense", "town": "Votuporanga", "ground": "Plínio Marin" } ] },
  { "from": [ "bra_nat_first", "bra_nat_second" ], "order": "reputation", "count": 32 }
]
```

  - **The team the database already has** is used as it is: it is the club with the other's name and `U20`, `U21`, `Sub-20`, `B`, `II` or another such mark at its end; without it, the club's second team in a pair of `b_teams` (§8.6).
  - **A club of a list (`clubs`) without a youth team gets one when the career begins**: "Fortaleza U20", with the ground, the colours and the country of the club, little known, in no league and without a squad. A club the database does not have is made from what the file says: the name, the town (`town`) and the ground (`ground`: a name, or an object as the `venue` of §3.2), which are the database's when it has them. The `ground` holds for a club that is the host of its group too (`"host"`, §3.2).
  - Only the teams of the competitions the career plays are made. Each takes the place of a club that closed and that nothing in the database cites, which the game would throw away: it lives in the save as any club, no other competition calls it, and the files of the database are never written.
  - **A source** (`from`) looks for clubs, by their division, their place and their reputation, and the team of each comes in; one without a team is left out. The places left go to the teams of the best known clubs.
  - **Who plays:** the players of the team. What is missing in each match the game makes up with the ones it generates itself (the names in grey), here from 17 to 20 years old and as good as the club asks (`squad.grey_players`, §3.5). They cannot be signed.
- **An access list by the ranking.** Each line is a plain source: it takes `round`, `class`, `count`, `order`, `in_front` and the years. The Champions League's of today, in a cup whose qualifying knockout has four rounds (`"round": 5` goes straight to the table, `"round": 4` enters the play-off):

```json
{ "from": { "rank": [1, 4], "of": "uefa" }, "positions": [1, 2, 3, 4], "round": 5 },
{ "from": { "rank": [5, 5], "of": "uefa" }, "positions": [1, 2, 3], "round": 5 },
{ "from": { "rank": [6, 6], "of": "uefa" }, "positions": [1, 2], "round": 5 },
{ "from": { "rank": [7, 10], "of": "uefa" }, "positions": [1], "round": 5 },
{ "from": "uefa_champions_league", "winner": true, "repeat": "next_in_table", "round": 5 },
{ "from": { "rank": [11, 14], "of": "uefa" }, "positions": [1], "round": 4 },
{ "from": { "rank": [15, 22], "of": "uefa" }, "positions": [1], "round": 2 },
{ "from": { "rank": [23, 55], "of": "uefa" }, "positions": [1] }
```

  - The holder comes after the leagues. If it is in already, `next_in_table` gives the place to the next one of its country. To give it to the champion of the next country, the line below is `{ "if_same_club": { "from": { "rank": [11, 11], "of": "uefa" }, "positions": [1], "round": 5 } }`.
  - `without` takes countries out of the count, and the ones below move up: `{ "rank": [1, 4], "of": "uefa", "without": ["rus", "Liechtenstein"] }`. Write it the same in every line of the list.
  - `count` is for the whole line, not for each country. A line with one country more than its places takes up the one left over.
  - A country the database does not have sends nobody: the original database has 51 in Europe. Leave the first round with `"teams": null`, and it takes the clubs there are; with a number, the ones it lacks come from the best of the continent. The other rounds say theirs, and the last one how many win.
  - The boards, the leagues and the table of the coefficients tell the places of these sources in the Champions League and in the UEFA Cup: as many as the places they ask a country for, and in the UEFA Cup one more, of the winner of the national cup.
- **A ranking of clubs** (`ranking`, at the top of the competition's file) puts the clubs in order by the points of a list, as UEFA's coefficient and the rankings of CONMEBOL, the AFC, the CAF and Brazil's federation do:

```json
"ranking": { "seasons": 5, "clubs": [
  { "club": { "id": 3766, "name": "FC Bayern München" }, "points": 147500 },
  { "club": { "id": 9413, "name": "Real Madrid C.F." }, "points": 144500 }
] }
```

  - **Where it holds:** wherever an order of clubs is accepted, with the word `ranking`: the `order` of a line of `entrants` and the table's (`table.order`), the `sort` of the pots (`deal`, `opponents`), the `seeds` and the `cross` of a knockout (§3.2) and the tie-breaks (`tiebreaks`, §3.1).
  - `points` is a whole number, in any scale (144500 for 144.500), the sum of as many seasons as `seasons` says (5, without it). A club that is not in the list comes after the ones that are, by its reputation. The list may be empty: everyone then begins by reputation, and the points are the career's alone.
  - **One ranking for several competitions:** `"ranking": "uefa_champions_league"` is the one of that file. All that use it give points in it.
  - **As the years go, the career takes the place of the list.** As each season begins a part of the list goes out (a fifth, of five seasons) and the season that ended comes in: two points for a win and one for each side in a draw, in every match of the competitions that use the ranking but the qualifying ones (the knockouts a cup plays before its first league phase or groups), in the scale of the list. The whole season gives out as many points as one of the list's did on average, and each club has its share. After five seasons nothing is left of the list. Within a season the ranking does not change, and the points are in the save.
  - In a competition of national teams without `ranking`, the word is the game's own FIFA ranking, on the day it is asked.
  - A club of the list that the database lacks stays out, and the validator says them all in one sentence.
- **A country whose league the career does not play** is in the same list, with no file and nothing more to write: its `positions` go by the reputation of the clubs. Its cup is not played either; the place of the winner of the cup then goes to the next in the order, with `repeat`:

```json
{ "from": { "rank": [1, 32], "of": "uefa", "role": "nation.main_cup" }, "winner": true, "repeat": ["runner_up", "next_in_table"] }
```

- **Two paths to the table** (the champions and the others). One is the cup's qualifying knockout, stage −1. The other is a knockout stage with `"phase": 0`, played beside it. The ones that are not of stage −1 wait (a `round` after its last one) and come in by `entrant:N`, their place in the list:

```json
"entrants": [
  { "from": { "rank": [1, 8], "of": "uefa" }, "positions": [1], "round": 3 },
  { "from": { "rank": [1, 2], "of": "uefa" }, "positions": [2], "round": 3 },
  { "from": { "rank": [3, 6], "of": "uefa" }, "positions": [2], "round": 3 },
  { "from": { "rank": [9, 24], "of": "uefa" }, "positions": [1] }
],
"stages": [
  { "type": "knockout", "stage": -1, "rounds": [{ "teams": [16, 8, 16, 0] }, { "teams": [8, 4, 0, 0] }] },
  { "type": "knockout", "stage": 0, "phase": 0, "rounds": [{ "teams": [4, 2, 4, 0] }],
    "sides": ["entrant:11", "entrant:12", "entrant:13", "entrant:14"] },
  { "type": "groups", "stage": [1, 4], "phase": 1, "count": 4, "size": 4,
    "sides": { "drawn": [["entrant:1", "entrant:2", "entrant:3", "entrant:4"], ["entrant:5", "entrant:6", "entrant:7", "entrant:8"],
      ["entrant:9", "entrant:10", "stage:0:1", "stage:0:2"], ["table:1", "table:2", "table:3", "table:4"]] } }
]
```

  Here `entrant:1` to `entrant:10` go straight in, 11 to 14 are the path of the runners-up, with two winners (`stage:0:1` and `stage:0:2`), and stage −1 is the one of the champions, with four (`table:1` to `table:4`). In a path of several rounds the `sides` are all the ones that enter it, in the order of the rounds, and `teams` says how many in each: `[8, 4, 5, 6]` are five that enter there, after the first six of the list. When the ones each round knocks out go on in another cup, write each round as a stage of one round, with the same `phase` in the two paths (§3.5).
- **Who gives the places:** in UEFA's three cups and in the Libertadores the file chooses. With `{"continental": "<the cup itself>"}` the clubs are the ones of the game's distribution; without it the file says them all, and the marks of the distribution are taken back first.
- **The continental places of a nation** (`by_nation`, in the `entrants` of the cup that receives the clubs) hold in the game's own cups, without `"engine"`: how many clubs the nation sends to each round, and which ones.

| Cup | Members |
|---|---|
| `uefa_champions_league` | `groups`, `qualifying_3`, `qualifying_2`, `qualifying_1` |
| `uefa_cup` | `first_round`, `qualifying` |
| `uefa_intertoto_cup`, `conmebol_libertadores` | `places` |

```json
"entrants": [ { "by_nation": [
  { "nation": "aut", "groups": 1, "qualifying_2": 1, "from": [ { "from": "aut_bl", "positions": [1, 2] }, { "from": "aut_cup", "winner": true } ] },
  { "nation": "sco", "groups": 0 }
] } ]
```

`from` is a list in the words of `entrants`, in the order the places are given; without it, the game's own order. A nation that is not named keeps the game's numbers. Whoever gives one number gives them all: a member that is missing is zero. **The sums have to stay the game's:** a place more for one nation is a place less, in the same round, for another. When they do not, when a nation gets more places than it can fill, or when the Libertadores or the Intertoto would be left short, every nation keeps the game's places, and the player is told.

### 3.4 What the engine reads today

A competition of the original game has two ways to be played, and its file says which:

- **By the game's code**, which is how all of them come. The code builds it, and only what is in the table below can be changed.
- **By the hub**, with `"engine": "data"` in the file. The game's code of that competition does not run: everything comes from the file, the structure too. This is how the number of clubs, the legs, the stages, the rounds, who enters and the season's turnover change. A new competition, or one of a new nation, is always played this way and does not need to say it.

The rest of this section is about the first way; §3.5, about what the second one adds.

Each competition's code builds its own, as always, and only what the player's file changes goes over it. A value out of range is left out, with a line in `ddraw.log`.

| Member | Range |
|---|---|
| `constructor.discipline` | 0 to 42, 255 (none), `"own"` (of this competition alone) or the `id` of a body of the nation (§8.4) |
| `constructor.importance` | 0 to 20 |
| `constructor.ground_capacity`, `ground_seated` | 0 to 32,767; `null` = no requirement; only in a league |
| `rules.bench`, `rules.subs`, `rules.final_bench`, `rules.final_subs` | 0 to 9 |
| `rules.fixed_numbers` | 0 or 2 |
| `rules.points_win`, `rules.points_draw` | 0 to 9; only in a league |
| `rules.tiebreaks` | one to four names, of the ones the game has (§3.1); only in a league |
| `rules.promotion.direct`, `relegated` | 0 to 20; only in a league |
| `table.prize_fund`, `table.prize_mode` | the amount; 1 or 2, only in a league |
| `table.prize_share`, `table.tv`, `table.match_prize` | the amount, where the code already pays one; where the original's `tv` has one for each division, it can be one for each (`{"eng_prm": 5000000}`) or one for all |
| `calendar` and the stages' rounds | dates, weekday, slot, TV, draw, tie rules and prizes, with the same number of rounds |

An amount is a whole number from 0 to 2,147,483,647, and a league is a competition of `class.type` `league`.

In a stage the same members hold by their last name (`stages.0.points_win`): outside a league that is how the points and the tie-breaks of the groups change, with `head_to_head` only where the original has it. Its `stage` is its number in the game's code; a stage that comes without it takes the one of the original's stage at the same place, when both lists have the same length. What the engine reads of the nation files is in §8.

**A list of rounds goes in whole, or the code's holds** and the log says why. It has as many rounds as the original's file; every match has its time of day (`slot`; in a match day, `time`), and the ones with a day of their own (`tv`, `group_matches`, `match_days`), up to eight in a round, their `weekday` too; a match of `group_matches` is of a round the stage has; `prizes` and `pairing` have three numbers, and `bits` three or four; a prize goes from −1 to 2,147,483,647. A round that gains a third match (extra matches plus matches per tie) needs the fourth number of `bits`, and one that gains the bit 0x100 needs its `match_days`. The number in a TV match's `match` and in a match day's `slot` is only the order: they are written one after the other, and the list ends after the last or at a match day of `code` −1, which has no other after it.

**The structure asks for `"engine": "data"`** (§3.5): number of clubs, legs, `club_type`, `match_category`, play-off places, the words of bits, who goes through a stage, leagues above and below, the number of rounds, the `teams` of a round, a drawn `home` (`"drawn"`) and, in the `calendar`, `cycle`, `setup` and the year-end rule. Each competition's code is written for its own structure; without the mark the change is left out, and the log and the validator say which. The editor puts the mark by itself when the structure changes. The log also says what another list of the stage covers: `rounds` beside `rounds_from_main`, `rounds_by_group` or `rounds_by_group_half`, and the `tv` of a round beside `group_matches`; and also the `match_days` of a round without the bit 0x100.

**Promotion and relegation go in pairs:** as many clubs go down from a league as come up from the one in its `league_below`. Give the same number to `relegated` in the file of the first and to `direct` in the file of the second, from one to half of the smaller table (play-off places apart). Where the original's own numbers are not such a pair (play-offs, groups), as in England, the change goes in only with `"engine": "data"` (§3.5): the editor puts the mark, and the validator warns when it is missing. It is also left out, with the reason in the log, when an option of the game has other numbers. In the editor the other half goes along: changing how many a league sends down, or its size, changes in the same step the `direct` of the league below and the places the play-offs of the two name, and the window says what changed. With more than one league below, it says how many have to come up, and the person chooses from where.

### 3.5 A competition the hub plays (`"engine": "data"`)

- **Four types:** `league`, `cup`, `super_cup` and `group_cup` (`class.type`). The ones the library still has as `continental` or `international` are the code's: the validator warns, and the mark does nothing. Of the ones of clubs between nations, UEFA's three, the Libertadores, the Mercosur, the Merconorte, the Intercontinental, the Interamerican and the super cups are played from their files already.
- **A ladder is played whole.** The leagues that exchange clubs have one turnover only: when one of them has the mark, the others of its `turnover.ladder` are played by the hub too, each as its file says. The log and the validator name them.
- **A cup of the original that is not held** (the Intertoto Cup, after 2008): `"engine": "data"` and `"entrants": []` in its file. It is not made, and the game's distribution marks nobody for it. It is for the cups of clubs between nations.
- **Cups that go together.** When one of UEFA's three (Champions League, UEFA Cup, Intertoto) has the mark, the hub plays the three; and the Intercontinental goes with the Libertadores. The code of each writes clubs into the object of another. The log says which.
- **The cups of the country go along** when a league gets another number of clubs, or when a new league comes in. The code of each cup counts on the exact number of clubs of each division of the original, and stops the game when one is missing. So the hub plays the cups of the country too, each as its file says, and the log and the validator name them. Seven stay with the code, for only it knows who enters: the FA Cup, the Football League Trophy, the Italian Cup and the Serie C Cup, the Copa do Brasil, Brazil's Champions Cup and the MLS All-Star match.
- **The list of rounds is the file's.** It does not have to be as long as the original's, only long enough for the clubs and the legs; a league has to be over before its nation's season turns.
- **A short list.** One with less than half of `table.clubs` says only who comes in: the clubs the division has already stay, and then it is settled as always.
- **The lists of clubs by year.** In a league, the line of `entrants` with `clubs` says who plays it: `{ "from_year": 2027, "until": 2027, "clubs": [...] }` holds in the season of 2027. A line without years holds only as the career begins. A dated one also at each turnover up to the season the player begins in: a career that begins in 2027 on a database of 2026 has the real clubs of 2027, not the ones the simulated season would give. From then on it is as it was played.
- **A list that holds with some databases alone:** the `if` (§3.3) of a line with `clubs`. `{ "if": { "not": { "from": { "nation": "bra" }, "section": "bra_reg_rio" } }, "clubs": [...] }` puts the clubs in the state league only when the database says the state of none. It is answered once, as the career begins, with the clubs still where the database has them, before any list, and the answer holds for the whole career. `plays` is of no use here: the career has no competition yet.
- **In a small or minimum database**, the clubs of the leagues that go by the second division of the club (the state leagues) and the ones a file cites stay in the database and keep their squads (not the ones that are only in a country's rule of the squads, as `clubs_sign_only`), as those of a division.
- **The number of clubs is kept.** At the start of a career and at each turnover, a division with too few clubs or too many is brought to its number: the worst placed go down, and the best of below come up. So it is with a list of clubs (`entrants[].clubs`) longer or shorter than the league, and the validator warns. The same goes for a division of the ladder that the career does not load, for a cup of the game's own code may need all of its clubs. When the division below has too few, the best clubs of the country come from the divisions the hub does not know. The parts of a division with a name of their own in the database (the groups of Spain's Second B, the Swedish sections) count as the division. When clubs move before the career starts, the regional groups are made again (`regroup`).
- **It says no to what cannot be held.** A league with too few clubs, or with too few rounds, is left out, with the reason in the log; the career goes on without it.
- **A new competition between nations** (`identity.confederation`, no `nation`) is a `cup`, a `super_cup` or a `group_cup` with `entrants`; a `group_cup` of one group alone is the single table of all against all. One of a continent is in the career that has a playable nation of it, as the Champions League; one of the world (`fifa`) or of Africa (`caf`), in every career. With no `dates.setup` it is set up when the continent's season turns (21 June in Europe, 10 January in South America). Give it `rules.club_type` 2, clubs of several nations: the referees are neutral. With no `constructor.discipline` its cards count in it alone (§8.4), by the continent's rule (UEFA, CONMEBOL, AFC, OFC) or, in North America, in Africa and in the clubs' world ones, by a plain one.

- **A `cup` with stages after its own knockout.** Stage −1 is a qualifying one, and the others of `stages` (groups, a table, other knockouts) come when it is over, as in the original's Champions League. In their sides:
  - `table:N` is the Nth of the qualifying knockout: the winners of its last round, then the ones it knocked out. A knockout of one round with several ties has several winners. Write each round as a stage of one round, and the ones each knocks out have a place: in one of 14 ties, `stage:0:15` to `stage:0:28`. Another cup takes them by the same name (`uefa_champions_league:stage:0:15`) and waits for them.
  - `entrant:N` is the Nth of the list of who enters. The ones that wait for a stage come from a source with a `round` after the last of the qualifying knockout: in one of three rounds, `"round": 4`. Put those sources first, and `entrant:1` on are the ones that wait, however many enter the qualifying knockout.
  - Without `round`: when `table.clubs` is more than the clubs the rounds of the qualifying knockout take, the first of the list play it, and the others wait. The sources go from the highest stage down, all with `"in_front": true`, and the list comes out with the qualifying ones in front.
  - A stage that takes clubs from another cup is made on the day their stage is over, or on the next: its first match comes three days later at the least (the validator warns).

- **Clubs that come into a round from other cups** (`sides` of the round, in the knockout a cup begins with), as the UEFA Cup takes the ones the Champions League knocks out: `"teams": [32, 16, 8, 137], "sides": ["uefa_champions_league:stage:0:3", ...]`. They are the last of the ones that enter there (the third number of `teams`), and `table.clubs` counts them: in a cup of 160 where eight come so, the sources of `entrants` bring 152. The draw of the round waits until the other cup decides them, a day at a time, and they get the mark of this one.

**The turnover** (`turnover`) is the one in the file of the league at the top of the ladder:

| Member | What it says |
|---|---|
| `ladder` | the levels, from the top down: a competition, a list of parallel ones, `{"division", "section"}`, or `{"others": true}` for all the country's other clubs. It is what the engine reads; `chain`, `led_by`, `mode`, `steps` and `swaps` describe the original's code |
| `by` | `"reserve_division"`: the clubs have these levels as their other division (the ladder of a state of Brazil, below) |
| `same_year` | `true`: who goes down plays the level below in the same year; or a list of pairs, `[["bra_rj_a2", "bra_rj_b1"]]`, only between those leagues (below) |
| `pairs` | whether each club that goes up changes places with one that goes down: one answer for all the exchanges, or one for each |
| `ground` | the leagues a club goes up to only with the ground they ask for |
| `feeder` | how the divisions nobody plays send clubs up: `picks`, `count`, `to` (a division, or `{"division", "section"}`) or `to_each`, `one_each`, `b_teams`; `"weighted": true` puts all of their clubs in the draw, each with a chance as large as its reputation. When the database has no club in the last level (Scotland), the ones of the country in no division the hub knows come, and who goes down joins them. When there are fewer clubs there than go down, the best placed of the relegated stay |
| `areas` | where each parallel division of a level is from: `[{"division": "arg_primera_b", "city": "Buenos Aires", "km": 80}, {"division": "arg_federal_a"}]`. The one with a city takes only the clubs with their ground up to so many km from it, and the ones without, all the others. Who comes down from above goes to the one of its area, and each completes its number with clubs of its own area |
| `joins` | in the file of the league itself: `[{"club": "Western United FC", "in": 2026}]`, a club that comes into it in the season that starts in that year, whatever it played before. The number of clubs is still the one of `table.clubs`: when it does not grow, the worst one leaves |
| `regroup` | the parallel divisions made again by `latitude` or `longitude`; `"as_the_game": true` for the game's own split of the German Regionalliga, the Spanish Second Division B and the Swedish Second Division; `size` is how many clubs go to each (when the country has fewer clubs than they ask for, each keeps the number it has, and what is lacking does not pass to a neighbour that is whole), and `"if": "held"` makes them again only when the career plays them. `of` is the division they are sections of, or one section of it (`{"division", "section"}`), to be split again. What the file says of the season that begins holds. At the start of a career they are made too, when the database does not have the clubs split so already or when a club changed division |
| `at_start` | clubs the database keeps under a name that is no league's, moved to the division they play in |
| `serie_c_entry` | how many clubs of no league (`clubs`) enter the last division each season, in the place of the ones it sends away, drawn among the `shuffle_best` best |
| `state_exchange` | the exchange between the Brazilian state leagues, by the game's own routine; it also gives the Brazilian Cup its clubs, when the cup is the game's |

**The ladder of a state.** In Brazil, a club's division is the national one, and its state league is the other (`reserve_division`). The club's page shows the state league while it is played and, once it is over, the national division. A state league with `"by": "reserve_division"` in its turnover leads its own ladder, and each level has `"table": {"club_field": "reserve_division"}`:

```json
"turnover": { "by": "reserve_division",
  "ladder": [ "bra_reg_rio", "bra_rj_a2", "bra_rj_b1", "bra_rj_b2", "bra_rj_c", { "db": "Brazilian Rio de Janeiro Lower Division" } ],
  "same_year": [ ["bra_reg_rio", "bra_rj_a2"], ["bra_rj_a2", "bra_rj_b1"], ["bra_rj_c", "bra_rj_b2"] ] }
```

- Going up or down in the state changes neither the national division of the club, nor its board, nor its contracts. A new division, which has no clubs in the database, takes the best of the levels below in the same state; never the ones of another state, nor the ones the database gives no state: with too few clubs it has fewer.
- The game's own exchange between the states (`state_exchange`) leaves out a state that has a ladder.
- **The final places of each state league are kept in the save**, from the ones who went furthest to the others: the champion, the runner-up, the semi-finalists; then the table; last, the ones who played for staying. By them the game's Brazilian Cup chooses the clubs of the state, and a file names them (§3.3): `{"from": "bra_reg_sp", "by": "reserve_division", "order": "position", "count": 3}`.
- **`same_year`**: with `true`, each level sets up its season when the one above ends, with the clubs that have just come down, and the promoted go up at the nation's turnover. With a list, only the leagues of the pairs do it, and the others exchange clubs at the turnover: in `["bra_rj_a2", "bra_rj_b1"]`, the A2 ends, and who goes down from it plays the B1 in the same year. A pair goes either way: in `["bra_rj_c", "bra_rj_b2"]`, who goes up from Série C plays the B2 in the same year, and who goes down from the B2 joins the C at the turnover. The two leagues are neighbours in the ladder, the second is not the one at the top, and its first match has to be after the last one of the other. The league's number of clubs (`table.clubs`) counts the ones that come this way: a career begins with so many fewer in it.

**A cup with groups as a level of a ladder.** A `group_cup` with `"table": {"division": "<its own id>", "clubs": 32}` and `rules.league_above` is a division: the clubs that have it as theirs play it. Up go the winners of the stages with `"decides": "promotion"` and, of the final (`"decides": "title"`), the champion with `"places": {"direct": 1}`, or both with 2; when the title is of a last table, its `places.direct` first ones. When no stage says who goes up, the first of the final places do, as many as come down to it. Down go the last `rules.promotion.relegated` of each group, and the losers of the stages with `"decides": "relegation"`. All this of `title` holds in a league too.

**A division whose clubs are chosen every year.** A level that has `entrants` with `from` (the Série D) exchanges no clubs: at each turnover it is played by the ones its lines find, but for those in the levels above; who is not on the list leaves. What is missing comes from the best of the country (of the state, in a state league). The four that came down, and the three best of São Paulo that are not above:

```json
"entrants": [ { "from": "bra_nat_fourth", "came_from": "bra_nat_third" },
              { "from": "bra_reg_sp", "by": "reserve_division", "order": "position", "count": 3 } ]
```

**Other members only the hub reads:**

- `table.order`: the order of the clubs in the table before the first match, which the fixtures and the parallel tables follow: `reputation`, `strength`, `latitude` (from the south), `longitude` (from the west), `last_season` (the division of last season, then the place in it) or `drawn`; `shuffle_best` draws the best among themselves. Without it, the database's.
- `deductions`: the points taken from a club before the first match, as a negative number: `[{"club": "Derby County", "points": -21}]`, in the competition, in a change by year (§4) or in a stage. In the competition, it holds in a league the game's code plays too.
- `starting_points`: what each club begins with, by its place. In a stage, the order its clubs come to it in (`sides`); in a league, the last season in this division. A list, `[2, 1, 0, -1]`, or `{"places": [6, 5, 4, 3, 2, 1], "by_points": [{"from": 10, "points": 0}, {"from": 15, "points": 1}]}`: the band of the points won in the table before adds its own, and who is below the first one begins with zero.
- `place_prizes`: the money of each place, from the first on, paid when the table is over. In `table`, of the league's table; in a stage, of each group.
- **Relegation by the average** (`class.modes.relegation`: `"average_3_seasons"`): down go the clubs with the fewest points a match in the seasons they have been in the division without leaving it, this one and the ones before. The save keeps each season, and the page of the averages on the league's screen shows the sums. It is worked out as soon as its table is over, before a play-off takes its clubs: when every relegation is by the average, the ones who play for staying (`rules.promotion.playoff_down`) are the next of it, not the ones of the table. One that goes down by it and loses the match for staying as well counts once, and the next of the averages goes down too: in Argentina the last of the table of the year goes and, of the others, the worst average. In `modes_params.averages`:

| Member | What it says |
|---|---|
| `seasons` | how many seasons count: 3, or 2 |
| `relegated` | how many of the `rules.promotion.relegated` go down by the average; the others, by the table. All of them, when it is not said |
| `table` | the table with the points and the matches of the whole season: `"table"` or `"stage:1"`. Without it, the one that adds everything up (`"carry": "sum"`) or, when there is none, the league's own |
| `before` | the seasons from before the career, from the oldest to the last: `[{"club": "River Plate", "points": [86, 78], "games": [38, 38]}]`; 0 matches in one the club did not play in the division |

- `rules.keeps_size` (`true`), in a league of parallel tables or beside another at the same level: each group keeps its number of clubs. From a group go down its `relegated`, one more for each club that comes to it from above and one fewer for each that goes up from it. It is the rule of the German Regionalliga, of the Belgian third division and of the Spanish Tercera: `"promotion": { "playoff_up": 1, "relegated": 3 }, "keeps_size": true` gives two relegations to a group that a club goes up from and none comes to, and five to one that takes two from the 3. Liga and sends nobody up. The club that comes down is of the group of the club nearest to its ground. The total does not change, for as many come as go up: `relegated` is the number the sums above and below close with, and is how many come up to the group from below. During the season only the ones that go down in any case are given as relegated; the others, when the leagues above and the play-offs are over. A division of one table does not need this: a place more or fewer is put right at the turnover (§3.6).
- `rules.points_extra_time`: the points of a match won in extra time.
- `rules.points_shootout`: the points of who wins on penalties a table's match that ended level; who loses there has the ones of a draw (2 and 1). Without it, who wins has the ones of a draw and who loses has none. What sends a drawn match to penalties is the 1 of `rules.word_ab`, in the competition's own table, and of `match_rules`, in a stage's.
- `records`: what goes into the careers of players and managers when it is not what the game says of a league. `qualified` is the name of the stage, the name of the round and the weight; `"knocked_out": false` writes nothing for who loses the play-off for the title, and `"relegated": false` nothing for who goes down.
- `club_status`: what a club is, by the division it plays in: `{"stays": "professional", "relegated": "semi_professional"}`. `stays` holds at the turnover for every club the league has in the new season, the promoted ones too. `relegated` holds for the ones that go down from it, if the division they go to does not say its own. The words are `professional`, `semi_professional` and `amateur`; in a league that is played the game leaves no amateur, who turns semi-professional. Without `club_status` or `caps`, a first division where three clubs of every four are professional makes the ones that come up professional too.
- `table.predicted`: the place the press expects of each club of the parallel tables together, from the best reputation down, as in the Brazilian Serie C (`[1, 2, 3, 3, 5, 5, ...]`). Without it each table has its own, from the first to the last.
- `modes_params.progress_codes`: the place the board and the screens see for a club that is still in (`current`), at its best (`best`) and at its worst (`worst`), by the place in the table: `{"current": {"2": 1}}`.
- `mark` in a cup between nations: the clubs that enter are marked as in it. By this mark the national cups spare the clubs that play abroad, the board sets its goal, the squad is registered for Europe and the players weigh whether to leave. A club has one mark. A new cup of UEFA with it has the squads registered, and who played for another club may not play in it, as in the original's three. `true`: it ends when the club goes out of the cup; `"season"`: it lasts until the continent's next turnover, as in the original's Libertadores. A club that comes in halfway from another cup gets the mark as it enters the stage. A cup with a mark is set up when the continent's season turns or after it, for the turnover clears the marks.
- `coefficient` in a cup of UEFA: each result gives points in the coefficient of the nations, two for a win and one to each side in a draw, as in the original's Champions League, UEFA Cup and Intertoto Cup.
- `table.match_prize`: what each match pays, `win` to the winner, `draw` to each side of a draw and `loss` to the loser; with `"stage": "groups"`, in the groups alone; with `"stage": "table"`, in the main table of a league alone.
- `dates.setup` in a cup: the day the new edition is set up on (§4.1), when it is not the nation's turnover. The edition a career begins with waits for that day too, when the sources do not give all of its clubs before it (the ones a state championship of the same year sends out), nor when one of them is the winner of a cup that ends before it (the Libertadores of the year, for the Intercontinental Cup). In a year whose weekdays put a match that decides one of its `places` after that day, the edition waits for it, up to four days (the three a weekday may move the match, and the day after it), and never past the day before its own first match. It only waits for a cup that ends in those days: the Libertadores of January does not wait for the Brazilian Cup that ends in November. What is left of the edition is played before that day (§3.6), and a cup still being played even so starts the new edition as soon as it is over.
- `calendar.cycle` in a cup, of clubs or of national teams: `{ "every": 4, "first": 2006 }` holds it every four years, and 2006 is the year of one of the editions (it counts to the past too; for the first one to be 2010's, `"from_year": 2010` in every source of the `entrants`). The year of an edition is the one the `year` 0 of the rounds says. It asks for `dates.setup`, which is the last such day before the first match: an edition of June with `"setup": "27/12"` is set up in December of the year before. Between two editions the cup has no matches, and the table of the last one stays in sight. An edition that would have begun before the career does is not played.

- `squad.age_rule`: the limit by age of the competition, over the one of its country (§8.3), also in one the game's code plays. `{"age": 23, "over": 5}`: at most 5 named players over 23 on the day of the match. With `"over": 0`, or without it, who is over the age may not play. `"by": "year"` counts the age the player reaches in the year of the edition: 21 in the edition of 2027 is "born from 2006", whatever the day of the birthday. The game holds one limit of the named players alone: with an `over` greater than 0, the one of the foreigners does not hold in it.
- `squad.grey_players`: in a competition of youth teams (§3.3), how good the players the game makes up are: `{"ability": 30, "reputation_per_point": 90}`, which holds without it. `ability` is the one of the players of a club without a reputation; each `reputation_per_point` of the club's reputation adds 1. It gives 107 at a club of reputation 7000, 68 at one of 3500, 35 at one of 500, ten more or less. Their attributes are the ones of a player of the database with that ability.
- `dates.draw` in a cup: the new edition waits for this day, with the clubs of then, and from `dates.setup` (or the nation's turnover) to it the screen of the cup says when the draw is, in the place of the edition that is over.
- `table.sum_of`: the table has no matches of its own. It counts the ones of the leagues in the list, which the hub plays from their files, with its clubs in them, and is over when they are; then its stages are made, as a final. It is the aggregate table of the Apertura and the Clausura when each is a competition (`"table": { "sum_of": [ "par_apertura", "par_clausura" ] }`).

### 3.6 The safeguard

The hub checks what it plays, puts right what is wrong and goes on: the career never stops. Each repair is in `ddraw.log` ("mended: ..."), and nothing is written where nothing is wrong.

**What is built** (`central_mend.rs`, `central-base/src/mend.rs`):

- **The clubs of a league.** A division with fewer clubs than the season asks for takes the best placed of the division below, then the best of the country in no league, and they become clubs of the division; one with too many sends its last ones down. A Brazilian state league takes them from its lower division and from nowhere else; one without a lower division plays with the clubs it has and, in the season its file asks for fewer than in the one before, the last ones leave it. A league the database has no club of takes first the ones of the divisions of the country no file knows (the database calls it something else), those of "A Premier Division" before the others, by reputation.
- **The clubs of a stage.** A place its side leaves empty (a play-off nobody won, a competition that is off or was never made), or with a club that an earlier place has, takes the next one of the same list, then the next one of the table with nothing decided (for the places of a relegation play-off, from the bottom), then the best of the country, of the state (§3.2) or of the confederation by reputation, but for the ones that play in the leagues above; one that has a place in a stage played beside this one (the other semi-final, another group) comes in only when there is nobody else, and never in a table: the second half of a league that splits is smaller. In parallel tables the shortage is shared by all of them while each has five clubs or more; with fewer, only the first ones are held. The place of a club from outside in a stage of a league (`{"from": ...}`), when none is left, goes out: the clubs of the league itself have nothing to play for there. And the "18th" of a table of 15 clubs is its last one.
- **The calendar.** With fewer rounds than the clubs play, the generator makes the league's rounds again (§4.1), on the days of its own calendar or of the nation's season; when they do not fit, with a round robin less, down to one played on any day of the week. A stage, and a group of a cup, plays the round robins its own rounds hold; a group of a league with no rounds of its own plays on the days of the season's table.
- **A stage that cannot be played** is decided by the table: it becomes a table of its clubs without matches, in the order of the season's. The first of it is the champion, or goes up; the clubs of the league above keep their place in it; and the stages after it take their clubs from it, as if it had been played. Only a stage nobody can take part in is left out with the ones after it.
- **A league with fewer than two clubs, or no days**, rests that season, as a cup with too few clubs does: it is not active, the rest of its ladder goes on, and at the next turnover it is filled and tried again. Its places are the ones of the last final table: the turnover exchanges the clubs by it (first the ones that had just come down from the league above, last the ones that had just come up), and the cups of the game's own code that ask for the first ones of a league have them from there.
- **The turnover.** When fewer clubs went up than the tables, or their rules, send down, the exchange is finished by the final tables: the first ones of the level below that may go up, for the last ones of the level above. The ones refused for their ground and the second teams that may not go up are not counted. When fewer clubs come up than should go down, the best placed of the ones that would go stay, and not the last of the table; the log names them. Then each division is brought to its number of clubs (§3.5).
- **A loaded career.** A calendar that was made again is made as it was, a league that rests goes on resting, and the clubs of a table have it as their division.

**The matches, every day** (`rust/src/motor/central_watch.rs`):

| What is wrong | What the hub does |
|---|---|
| a match whose day passed without a result | it goes to the next free day of its clubs |
| a match that is no longer in the calendar | it is made again: in a table, for the clubs that lack matches (the pair that met the least), on the day of a round neither plays in; in a knockout, for the tie that waits for it |
| two matches of a club on one day, in the next seven days | the one of the less important competition goes to another day |
| a round of a knockout left behind without its draw | it is drawn that day |
| a stage that waits for another competition that has nothing left to play, or is not held | ten days after the last match of the two it goes on, with that table as it is |
| a season that will not be over when the country's turns (or on the cup's own day, `dates.setup`) | on the day before, or on the day itself when what is left is for that day, all of it is played at once, round by round and stage by stage; what does not move even so ends as it is |
| a season that closes without a champion on record | the best of the last stage, or the leader, goes on record |

`CM_CENTRAL_QUEBRA=WHAT:ID:N,...` breaks something on purpose, to see it put right: `empty` (N clubs out of the division at every start), `rounds` (the calendar loses N rounds), `twice`, `stage` and `unmade` (in stage N: a club twice, sides that give nobody, a stage that cannot be played), `alone` (one club in the season of year N), `stuck` (nobody goes up from the league).

### 3.7 Competitions of national teams

A new competition of national teams is a `group_cup` or a `cup` with `"rules": { "club_type": 4 }`. A `group_cup` of one group alone is a qualifying competition of a single table.

- **Where it is from:** a continent or the world (`identity.confederation`), never a country. It is held in every career.
- **The game treats it as one of its own:** it calls players up for each match, counts the result in the FIFA ranking, puts off the matches of the clubs that give players and shows it in the menu of the international ones.
- **Final phase:** `"roles": ["international_finals"]` in `identity`. Each team takes 23 players, who leave their clubs ten days before and go back when it is out. Without the role the call-up is for each match, as in a qualifying competition.
- **Who enters:** the sources of §3.3 find national teams in the place of clubs: `nations`, `{"from": {"confederation": "uefa"}}` with `order` and `count`, and the winner, the runner-up and the third of another competition of national teams. The places left go to the best national teams of the confederation, never to clubs. When the database has fewer teams than the groups ask for, the last groups are smaller, and a group of one team alone is over when it is made.
- **Hosts:** `"hosts": { "editions": [{ "year": 2003, "bids": [["Mexico", "United States"]], "status": "fixed" }] }`. Each edition has from one to three bids, each of one or two nations. With `"status": "closed"` the bids open eight years before, and one of them is drawn five years before, on the day of `decision`. The editions take turns: once past, one comes back after the last. A year the file leaves out has the original's host, when it has one, or the file's next. Less than five years from the start of the career there is no draw any more, and the first bid hosts. `year` is the edition's, and its matches have to be in that year. It also holds for a competition of the original's, without the mark `"engine"`.
- **Neutral ground:** in a competition with hosts it is in the host nation. In the `home` of a round 4 is the national stadium, and 64, 128, 256... are other big grounds; in the groups, the `value` of each match of `group_matches`. Two matches of it may be at one ground on one day, one after the other, and a host with no other ground free plays at the national one.
- **A qualifying competition** gives its places by the `places` of the final phase: `{ "hosts": true }, { "places": ["conmebol_q:1", "conmebol_q:2"] }`. It keeps its table until its next edition is set up. The `setup` of the final phase has to be after the last match of the qualifying one and before its next edition; the validator checks it.
- **Without a champion.** A qualifying competition ends in its table or in a play-off with several winners. A stage of one tie that is also for a place, and not for the title, says `"decides": "promotion"`: without it, its winner is the champion. The news and the records of the coaches then tell of the place of each team, in the competition it goes to; one with room for all of them, as the next edition of a Nations League, does not count.
- **Coaches:** the competition becomes the current one of each nation when the groups are made, and the federation says what it expects of the coach. At the end it judges him: in a final phase, by the round the team went out in, against the one the press expected; in a qualifying competition, by whether it got the place it was expected to.
- **The original's:** `{ "id": "fifa_world_cup", "engine": "data" }` gives the World Cup to the hub, and with it its six qualifying sections; the same between the European Championship and its own. The others (Copa America, African Nations Cup, Asian Cup, Oceania Nations Cup and Confederations Cup) go alone, and so do the two of clubs every two years (the Club World Championship and the Oceania club championship). The shape is in the `by_data` of each file: the dates and the places of each confederation are the code's, with the hosts and the holder counted in them, but the groups are always as many and there is no knockout before them (Africa's and the Caribbean's). The Olympics stay with the code, for the hub does not play with under-21 teams.
- **Promotion and relegation** in a cup with groups, as the Nations League: `places` without the name of a competition reads the edition of it before, with the ones who go up and down already exchanged: `{ "places": ["table:1", "stage:3:1", ...] }, { "from": { "confederation": "uefa" }, "order": "reputation" }`. The first edition has none before it, and the second source makes it by reputation.
- **Cards:** they count with the ones of the other competitions of national teams, in FIFA's body (0), without a word in the file. A national team serves only the bans of that one: with another body, or with `"own"`, the validator gives an error.

### 3.8 The names and the screens

None of this changes what is played. A text is one, or `{ "pt", "en" }`: the first with the game in Portuguese, the second in any other language. Another language in the middle of a career changes the texts.

```json
"new_competition": { "name": "Campeonato Carioca Série A2", "short_name": "Carioca Série A2", "gender": "m", "abbreviation": "RA2", "reputation": 4 },
"table": { "show": { "groups": "one" }, "label": { "pt": "Primeira fase", "en": "First Stage" } },
"stages": [ { "stage": 0, "type": "league", "labels": { "stage": { "pt": "Taça Rio", "en": "Rio Cup" }, "gender": "f", "groups": [ "Group A", "Group B" ] } } ]
```

| Member | What it says |
|---|---|
| `new_competition` | in a competition the database lacks, the row the game makes for it (`name`, up to 50 letters; `short_name`, 25; `abbreviation`, 3; `reputation`, from 1 to 20). In one the database has, the names shown in the place of its own. Without a `short_name` it is the `name`. The save keeps the database's names, so it still opens in the original game |
| `gender` | `"m"` or `"f"`: the article of the name in the languages that have one. Without it a new competition is masculine, and one of the database keeps what it has |
| `labels` in a stage | its names on the screens and in the news: the stage's (`stage`, with the `gender`) and each group's (`groups`, the first one's first). The groups come together in the chooser, by the stage's name or, when it has none, as "Group Stage". It goes over the `label`. In `table`, those of the parallel tables a league starts the season in: the first is the league's own |
| `label` | a number of the game's list of names, or a text; in `table`, the name of the season's table |
| `table.lines`, or `lines` in a stage | the lines of the table: what each place gives, with a colour, letters and a name (below) |
| `table.show`, or `show` in a stage | how the table comes: one group or all of them on the screen, the columns, the names of the lines (below) |
| `table.zones` | the older form of the lines, with the game's four alone: how many go through (`direct`), play for it (`playoff_up`), play to stay (`playoff_down`) and go down (`relegated`); for each group the season starts in. The letter shows only when no result can take the club out of its zone. The ones who go through have Q, or P when the league promotes by the table. Where there are `lines` it does not hold |
| `table.screen` | what the Table tab opens on. `"stages"`: the stage being played, without the season's table in the chooser. `"groups"`: the same as `"show": { "groups": "together" }`. `"overall"`, or nothing: each table by itself |
| `table.stage_menu` | other competitions that go into the chooser of stages of this one and out of the menus: the Apertura and the Clausura beside the aggregate table. The chooser is the same on the screen of each |

- **The stages with names of their own** are only of a competition the hub plays (§3.5): in one of the game's, its code gives the name. The names of `new_competition` and what the screen shows of the `table` (`lines`, `show`, `zones`, `screen`, `stage_menu`) hold for any.
- **The history.** A database of today already has the champion of the year it begins in. What the career simulates before the player comes in is not written over him; the champion of the first season he plays takes the place of the real one, once.

**The lines of a table.** `lines` is the list of the bands, in the order the table is read, from the top down. Who goes up and down stays in the rules: this is the screen alone.

```json
"lines": [
  { "places": 1, "name": { "pt": "Campeão", "en": "Champions" }, "mark": "C", "color": "gold" },
  { "places": 3, "name": "Libertadores", "mark": "L", "color": "blue" },
  { "places": 1, "name": { "pt": "Pré-Libertadores", "en": "Libertadores qualifying" }, "mark": "PL", "color": "cyan" },
  { "places": 6, "name": "Sul-Americana", "mark": "S", "color": "green" },
  { "places": "relegated", "name": { "pt": "Rebaixados", "en": "Relegated" }, "mark": "R", "color": "red", "from": "bottom" }
],
"show": { "groups": "one", "per_page": 4, "columns": [ "played", "won", "drawn", "lost", "difference", "points" ] }
```

| Member | What it says |
|---|---|
| `places` | how many places the band has, after the ones of the one before it: a number; the count of the league's own rules (`"direct"`, `"playoff_up"`, `"playoff_down"`, `"relegated"`), which the line follows when they change; or the places the table gives in a cup (below) |
| `from` | `"bottom"`: counted from the last place up. Of two such, the last one in the list has the last places: the play-off first, the relegated after |
| `color` | the colour of the button with the place, of the letters and of the line: `gold`, `blue`, `cyan`, `green`, `lime`, `yellow`, `orange`, `red`, `purple`, `grey`, `white`. Without it, the game's buttons and line |
| `mark` | up to three letters beside the club. They show when no result takes the club out of these places any more; with `"always": true`, from the first day |
| `name` | what the places give, for the row of names under the table |
| `line` | the line between these places and the ones beside them: `"dashed"`, the game's and the one that holds when it is not said; `"solid"`; `"none"` |

Any of them may be left out but `places`: a band with it and `"line": "none"` alone skips so many places. `"lines": []` draws none. When the bands add up to more places than the table has clubs, the first ones of the list have theirs.

**The places in a cup.** `"places": { "cup": "conmebol_libertadores" }` are all the places, one after the other from the line above down, that go to that cup next season. The cup's file says which (`entrants`, §3.3), by the ranking of the country on the day: an England that earns the fifth place in the Champions League has five blue places, with nothing changed in its own file. With `"round"`, only the ones that come into that round of the cup, and so one cup has two lines:

```json
"lines": [
  { "places": 1, "name": { "pt": "Campeão", "en": "Champions" }, "mark": "C", "color": "gold" },
  { "places": { "cup": "conmebol_libertadores", "round": 4 }, "name": "Libertadores", "mark": "L", "color": "blue" },
  { "places": { "cup": "conmebol_libertadores" }, "name": "Pré-Libertadores", "mark": "PL", "color": "cyan" },
  { "places": { "cup": "conmebol_sudamericana" }, "name": "Sul-Americana", "mark": "S", "color": "green" }
]
```

The cups take their clubs in the order they come in the list. The place of who wins the country's cup is not counted, for the table does not know who that is. In a championship or a relegation group the places go on from the ones of the groups before it. A cup the career does not have gives none, and the line is not there; in one the game's code gives out, its number holds. When no place of the table comes into the round said in `round` (the cup has another format, or the code gives the places out and tells no round), the first line of that cup has all of them.

**How the table comes.** `show`:

| Member | What it says |
|---|---|
| `groups` | what the screen of a stage with groups opens on. `"one"`, which holds when it is not said: one group, with its matches under it when they fit (up to eight clubs). `"together"`: all of them, one under the other. `"side_by_side"`: all of them, two in each row, with up to four columns (the matches, the goal difference and the points when it is not said) |
| `per_page` | how many groups on each page of the screen with all of them, up to 16. Without it, as many as the screen takes |
| `gap` | `false` takes out the empty row between one group and the next |
| `headings` | `"each"`, which holds when it is not said: the name of the group at the left, in the row of the headings of its columns. `"once"`: the headings once, at the top |
| `columns` | which columns, in this order: `played`, `won`, `drawn`, `lost`, `for`, `against`, `difference` (the goal difference, which the game does not show), `points`. Without it, the game's seven |
| `legend` | `false` takes out the row of names. Without it, the row is there when a line of the table has a name |

- **Where they hold.** In `table`, for the table of the season and each group it starts in. A stage that is a table has its own (`stages[].lines`, `stages[].show`); without `show` it comes as the `table` does, and without `lines` it has the game's lines. The bands are of each group, and the row of names is one for the page.
- **The list of the groups.** Whether it opens on one or on all, the screen has the Group button, beside the chooser of stages: "All the groups" and each of them by its name. The arrows beside it go to the next group or, with all of them on the screen, to the next page. A list that does not fit under the button goes in columns. With one a screen, it opens on the group of a club of the player's, or on the first, and the title is the name of the group, after the stage's when the file gives it one ("League B, Group A"). Stages that start on the same day, each with a name of its own, have a list each: the leagues A, B and C of a Nations League.
- **The groups that are only shown** (`display_only`, §3.2) take the place of the season's table when the file says `show.groups`, whatever it says: the screen opens on the first of them, the table goes out of the chooser, and the matches under a group are the ones its clubs play in it. Without it the screen opens on the table, and the chooser has both.
- **One reckoning for both.** The game and the editor draw by `central-base/src/table_view.rs`: what is arranged in one is what the other shows.

## 4. Rules that change with the year

`variants` (decision 2) is always a list. Each variant says when it holds (`from` and `until`, both years included, and `when`) and the members it changes:

```json
"variants": [
  { "until": 1999, "table": { "tv": 5000000 } },
  { "from": 2027, "until": 2030, "rules": { "promotion": { "relegated": 4 } } },
  { "when": "world_cup_year", "calendar": { "rounds": [] } },
  { "from": 2028, "stages": { "1": { "points_win": 2 } } }
]
```

- **They add up:** all the ones that hold in the year go in; when two change the same member, the last in the list wins. The change is member by member; `calendar`, `entrants` and each list are replaced whole. A variant can change a single stage, by its place in `stages` (the first is 0), and a stage can have `variants` of its own.
- **Conditions:** `world_cup_year`, `euro_year` (two years after it), `even_year` and `odd_year` come from the year. `format_2`, `two_or_more_exempt`, `nation_at_finals`, `group_format_1` and `group_format_2` only the code knows (they depend on the draw or on who qualified): the one that matches the rounds it built holds. In a competition of national teams played from its file the hub answers `one_exempt` and `two_or_more_exempt`: how many nations of the confederation the `exclude` of the hosts and of the holder leaves out of the qualifying, counted when the edition is set up. A variant whose `from` or `until` is not a whole number, or whose `when` is another name, never holds, and the log says which.
- **The player's file holds in every season**, over what the original's file says for some years (`variants`), for a number of clubs (`by_club_count`, which gives way to the variants) or of round robins (`calendar.by_legs`), unless the player's file gives that member there too. In a copy of the file, which repeats the rest too (more than the header, the `identity` and the texts), what is just as in the original is not a change, and those exceptions give way the same: for them to stay, the file has only what it changes and the original's `variants` (or `by_club_count`). The list of `stages` comes whole in any file: in it, what is just as in the original is not a change, and a stage's `variants` give way to what the stage itself changes; the same goes for the `by_legs` of a `calendar`, which comes whole too.
- **The player's `variants` go after the original's**, so they win; the log numbers them in that one list. A list that repeats some of the original's is the whole list, and an empty one drops them all.
- **A format that changes from one year to another** has the stages of both, each with `"made": false` in the years of the other: `{ "from": 2006, "stages": { "3": { "made": false }, "4": { "made": true } } }`. The season steps over the ones it does not have, and the ones after them keep their numbers, for who cites them too. A stage that takes clubs from one the year does not have needs other sides in that year: the validator says which.
- **In a nation**, the engine reads the variants of the `squad` block (except `contract_type_5_plays`), by the season of the match or of the club: Spain names 4 players from outside the EU up to 2000 and 3 from 2001 on (2 from 2003 on, outside the First Division and the Cup).

The original's 1999 and 2001 rules and the packs' points deductions are variants.

## 4.1 The competition's dates and the calendar generator

In the editor the generator writes the dates of every year: those of a league's table, up to the days before the stages that come after it, with the calendar of the other years when its rounds are too few, and the halves or periods of the season (`rounds_from_main`) with their share of the new rounds; and those of the stages of a cup, in each list of rounds the file has for some year, with the rounds a bigger group has come to need.

Each competition states its dates, all configurable. A stage (`stages[]`) may have `dates`, `generator` and `conflicts` of its own: what the last two do not say is the competition's, but for the `rounds` and the `legs` of a league's `generator`, which are of its table only. The season's variants (§4) hold for them too. A member these blocks do not have, or a value that does not serve, is an error with its path:

```json
"dates":     { "setup": "01/07", "start": "18/08", "end": "19/05", "close": "31/05" },
"generator": { "weekdays": ["sat", "sun"], "midweek": ["wed"], "breaks": [{ "from": "24/12", "to": "26/12" }, "fifa_dates"],
               "min_rest_days": 2, "slot": "afternoon", "midweek_slot": "evening", "legs": 2,
               "tv": [{ "weekday": "sun", "slot": "afternoon", "matches": 1 }] },
"conflicts": { "national_team_dates": "postpone", "banned_dates": "next_free_day" }
```

Instead of listing round by round, the hub builds the season from these blocks and puts it in the file as if written by hand: a league (`class.type` `league` or, without the type, `rules.legs` above 0) in `calendar.rounds`, each stage in `stages[].rounds`. What is written by hand still holds and comes first: the generator makes only the league and the stages that have no dates in the season. The original's calendar is written by hand too: for the generator to make another, the player's file takes it out with `"calendar": {}`. A date or a calendar the game does not read (`31/09`) is an error with its path, and not a round to make; a `generator` with nothing to make (neither a league nor a stage with a `type`) is an error too. The list goes over the rounds of the variants and of the club count (`by_club_count`) that hold in it; those of the other seasons stay in the file. The editor shows the generated rounds before saving.

Every round and every television match needs a `slot`, generated or written by hand: the game finds a match by the day and the time.

**`dates`:** day and month, the same every season. `start` and `end` are required without a nation and in a stage's own `dates`; its `setup` and `close` are the competition's when it gives none.

| Field | What it is | Without it |
|---|---|---|
| `setup` | the day the competition is built (entrants, table, draw): the first draw is not before it, and the first match is after it. A date later in the year than `start` is of the year before | with the nation's season |
| `start` | the first day a match may be on | the start of the nation's season, on its weekday |
| `end` | the last day a match may be on: the first such date from `start` on. From `18/08` to `19/05` the season goes over the new year; from `15/04` to `08/12` it stays in one year | the end of the nation's season, on its weekday |
| `close` | the last day for the match of a postponed round: the first such date from `end` on | only up to `end` |
| `year` | the year `start` falls in: 0 = the season's, 1 = the next one | 1 when the nation's season goes over the new year and `start` is not after the day it ends on (the cup that starts on `12/01`); otherwise 0. In a stage with `dates` of its own, the first such date from the competition's `start` on |

In the game, a cup the hub plays is set up on the day of `setup`, or at its nation's turnover; a league is always set up at its nation's turnover, for it exchanges clubs with the others. A competition is over with its last match: the champion, the places and the prizes come on that day, and the table stays in view until the turnover.

**`generator`:**

| Field | What it is | Without it |
|---|---|---|
| `weekdays` | the main days, the preferred first: with `["sat", "sun"]`, Saturday, and Sunday when Saturday is not free | `["sat", "sun"]` |
| `midweek` | the days used only when the main ones are not enough (`[]` = never) | `["wed", "tue"]` |
| `min_rest_days` | how many days without a match between two rounds, 0 to 14: with 2, after Saturday the next may be on Tuesday | 2 |
| `breaks` | the breaks (below) | none |
| `legs` | how many times each pair meets, 1 to 8. The stage's `legs` comes first | `rules.legs`, or 2 |
| `rounds` | how many rounds, 1 to 366 | the count from the clubs (below) |
| `slot`, `midweek_slot` | the time of the rounds on the main days and on the midweek ones | afternoon on Saturday and Sunday, evening on the other days |
| `tv` | the matches television moves to another day in each round on the main days, up to 8, as in `calendar.rounds[].tv` (below). Left out: the last round, and a television day that is not free or is too near another round | none |
| `draw_days` | in a cup, how many days before the matches the draw is, 1 to 60 | 6 |

**The television matches** (`tv`): each item of the list moves one match of the round, drawn by the reputation of the clubs, to the nearest `weekday` and to the time of its `slot`; for two matches on Sunday, write two items. `matches` is not how many: in the game it is the kind of broadcast, 0 to 4. With 0, 1 and 2 the match pays 25,000, 75,000 and 125,000 (a fifth or a tenth of it in the less developed nations); 3 is for national teams, and takes the match played in the country of one of the two.

**The breaks** (`breaks`), like the `banned_dates` and the `national_team_dates` of the nation's file, are lists of:

- `{ "from": "20/12", "to": "05/01" }`: a period of every year, both days in it. `to` is the first such date from `from` on: the winter break goes over the new year.
- `{ "date": "02/03", "weekday": "sat" }`: a day of every year, moved to the nearest `weekday` when there is one.
- with `"cycle_year"` (0 = a World Cup year, 1 to 3 = the ones after it), the period or the day of that year of the cycle only.
- only in `breaks`, `"fifa_dates"`: the nation's national-team dates.

**The national-team dates** are the `national_team_dates` of the nation's file (`[]` = none); without the list, the original game's for the nation's continent (`identity.continent`: `africa`, `south_america`, `oceania`, `europe`, `north_america` or `asia`) or for that of the competition's confederation (`identity.confederation`: `caf`, `conmebol`, `ofc`, `uefa`, `concacaf` or `afc`). When nothing says which they are, `fifa_dates` and a `conflicts.national_team_dates` other than `keep` are an error. A `date` also closes the day before and the day after it; a period holds as it is.

**How many rounds:** `generator.rounds`; otherwise what the file already says (`round_count`, or `games_per_club` when the clubs of the group are even); otherwise the count: the clubs less 1 (the clubs, when they are odd) times the legs. The clubs are the table's (`table.clubs`, divided into the `groups` as equally as they can be, or each group's with `clubs_per`; with `groups.sizes`, the sizes given, which add up to `table.clubs`, or one for all the groups) or the stage's (`size`, one number or a list, `groups` and `pots`, `clubs`); with groups of different sizes, the largest counts. Groups that play against another one (`cross`), against all the others (`others`) or by a matrix (`against`, times the legs, or the stage's `play`) have the rounds those matches take: against all the others, as many as the matches of a club of the smallest group, and at times one more when the clubs are odd. A table with `opponents` (§3.2) has a round for each match of a club. The derbies (`groups.derbies`) are one more round in each leg, and the only ones of a table whose groups are stages (`table.screen` equal to `fases`). When the clubs, the groups and the legs count the same as those of the original's competition, its number of rounds holds: it may have its season in parts, or rounds to spare. More than 366 is an error. The engine takes the list only with the number of rounds the game has for that league or stage (§3.4).

**On which days:** a day is free when it is between `start` and `end`, outside the breaks and the nation's banned dates (`banned_dates` and, with `calendar_roles.no_sunday`, every Sunday), outside the national-team dates if `conflicts` does not keep them, and with the minimum rest between it and the matches of the other competitions of the same clubs. The first round goes on the first free main day and the last on the last one. For the others, in this order: the fewest midweek rounds, the preferred days, and the most even distances, between the midweek ones too. The same request always gives the same list. When it does not fit, the error says how many rounds fit, and how many would with midweek days, without the breaks, with less rest or over the other competitions, and which other part of the competition (the table, a stage, the play-off) comes before or after the days left.

**Cups:** the file has the rounds of each stage (teams, `pairing`, prizes) and the generator gives each one its `draw` and its `match`. The second leg is on a free day too. The draw comes after the round before it is over, so between two rounds there is at least one day without a match: a final stage with matches on days in a row, like a national-team tournament's, keeps its dates written by hand. A replay takes the days of the `pairing` and a week more, and the rest counts after them. The replay of the last round may fall after `end`. The list of a cup's problems follows the same rules: the draw after the matches of the round above it, and the rest after that round's second leg and replays.

**Stages:** one after the other, in the file's order, within the competition's dates. The one with `dates` of its own, or with its dates written, stays on them, and the others fit before and after. Two stages with the days of one within the other's (or the same) are played at the same time, by other clubs, and may share days; when the days only partly overlap, the second begins after the first is over. One with a `generator` of its own beside another without dates needs `dates` of its own. In a league, a stage is made only with a `generator` of its own: another table without `dates`, or that begins in the first quarter of the main one's days (or in the same week), is of other clubs and takes the same days; a play-off, or a table that begins later, needs `dates` of its own, and when they are within the competition's the league is over before them.

**`conflicts`:** what to do with a round written by hand that falls, itself or its second leg, on a national-team date (`national_team_dates`) or on a banned date of the nation (`banned_dates`):

- `keep` (the default): it stays;
- `next_free_day`: it goes to the next free day, whatever the weekday;
- `postpone`: it is postponed to the next free day of `weekdays` or `midweek`.

The day, free for the second leg too and with the rest from the other rounds, is looked for up to `close`, or up to the next draw in a cup; without one, the round stays where it is. On another weekday, it takes that day's time and loses the television matches; on the same one, it loses only those on a closed day or too near another round, and the rounds beside it lose those too near it. A list with no round to move stays as it is written, with its year-end cases. The generator never uses a banned date, and uses the national-team ones only with `keep`.

**Several competitions together** (the league, the cup, the league cup): they are made in the order given, each clear of the written days of all that have clubs in common with it and of the days of the ones already made. These have no clubs in common:

- the ones of different nations or continents, unless one of them marks guests (`guest`). A continental one has the clubs of its continent, and a converted file, which says no nation, those of the nation its `id` begins with;
- two continental ones, and one of national teams with any other;
- the ones that take their clubs from different divisions of the same field of the club: a league, from its `table.division`; a cup, from its `entrants` (`by`, and less those of `exclude`). The FA Trophy does not meet the Premier League, nor one state's cup another state's league.

What the file does not say counts as having them: a place by the final table or by a role, a division given only by its number (`"@435"`) that no league of the set says it has. The hub also lists the clashes between finished calendars: the same clubs on the same day, or without the rest. The television days are no clash, because the game moves for television, when it can, a match of clubs without another one near; those of the lists made together give way to the matches of the others.

**The list in the other seasons:** like every written date, a generated one moves to the nearest such weekday each year, so the list of one season serves them all: in the same order and with the same space between the rounds, or a week more when a 29 February is between them. That is why, in a season with a 29 February, the dates after it are written one day later. What changes from one year to the next (the national-team dates, the weekday of each break, the other competitions) is followed only when the list is made again for the season. A competition that lasts more than a year (the World Cup qualifiers) keeps the dates written by hand.

Also weighing on the game, with fields already: the nation's season dates (contracts, budget, regens, closing), the transfer windows and the registration deadline, the squad (foreigners, bench, substitutions, numbering, B teams), discipline, money (prizes, TV, gate), importance and reputation, promotion and relegation (play-off, ground), the continental places and the cups' tie-breaks and draw.

## 5. Roles

A role is what the engine today decides by asking for a fixed key ("is it `KEY_CLUB_COMP_ENGLISH_PREMIER_DIVISION`?"). In the hub, the competition or the nation **declares** the roles it plays, and the engine asks for the role. The groups: `nation.top_league`, `nation.main_cup`, `nation.league_cup`, `nation.super_cup`; continental slots and registration; the nation's calendar (no match at Christmas, no Sunday, banned dates); grounds (neutral ground, the final's ground); named clubs; special divisions; friendlies and international dates; the international tournaments (`world.world_cup`, `world.club_championship`...).

## 6. Modes

What is logic and not value (decision 4) becomes a **mode**: a name from a closed set the engine implements, with parameters. Examples: `turnover: pyramid_chain | pairs | block`; `regroup: latitude | longitude | zones`; `draw: open | seeded | separate_nations | champions_league`; `relegation: table | average_3_seasons`; `exemptions: fa_cup | league_cup`. Discipline has its own, one per body (§8.4). The validator refuses an unknown mode. A new mode is new engine code (and joins the list). The closed list is `MODES` in `central-base/src/schema/competition.rs`; besides the examples, the original library uses `format` (`apertura_clausura`, `polish_split`, `two_halves_and_final`, `mls_conferences_playoff`...), `entrants` (`uefa_coefficient_bands`, `state_quota_fill`, `conmebol_nation_quota`...), `stages` (`promotion_playoff_and_playout`...), `table_fill`, `sections`, `split`, `runners_up`, `bottom_exchange`, `promotion_gate`, `legs_by_club_count`, `home`, `venue` and `squads`. A nation's transfer rules have modes too (§8.2 and §8.3).

## 7. Presets

A preset (decision 3) is a named set of values applied on top: it is how NickPatcher's options that change rules become data.

```json
"presets": [ { "name": "subs_seven", "label": "Subs: 7 named", "patch": { "rules": { "bench": 7 } } } ]
```

One that changes who goes up and down between two divisions is in the file of both, with the same `name`: applied in one, it holds in the other. Its `variants` go after the file's or, for the same years, over the file's own. In `round_fixes` the round goes by its number, from 0, or by −1: the first one that is as `from` says.

A preset can apply to several competitions (`"targets": ["eng_*"]`; `["*", "!eng_*"]` is all but the English ones) and live in a `pack`. The option of the NickPatcher screen applies the preset.

`"with_the_hub": true` turns the preset on by itself. It holds in every new career with a competition the hub plays (a new one or `"engine": "data"`), under the player's file: what that file says goes first. Only the original library marks one, and today it is a single one, `basque_not_foreign`. To turn it off, the file of Spain says `"squad": { "not_foreign": null }`. A career without a competition of the hub stays as the original.

It goes in as a file with only what it changes (§1): it holds in every season, and what it gives leaves the file's `variants`. Three parts go in another way:

- `stages`, and the `rounds` of a stage, go one by one over the file's: in a list, by the order (`{}` leaves one as it is); in an object, by the number, from 0 (`{ "2": { "points_win": 2 } }`).
- `calendar` goes in whole, in the place of what the file has.
- With only `append_rounds` or `round_fixes`, the file's `calendar` stays: the rounds of the first go at its end, in each variant's calendar too, and the second is the list of the rounds that change their date.

## 8. The nation

```json
{
  "format": "cm0102-central", "version": 2, "kind": "nation", "id": "bra",
  "identity":   { "db": "Brazil", "continent": "south_america" },
  "roles":      { "top_league": "bra_nat_first", "main_cup": "bra_cup", "league_cup": null, "super_cup": null },
  "competitions": [ { "id": "bra_nat_first" }, { "id": "bra_cup" } ],
  "season":     { "start": "18/01", "start_weekday": "sun", "start_year": { "base": "start_date_plus_4_weeks", "offset": 0 },
                  "end": "14/12", "end_weekday": "sun", "end_year": { "base": "start_date_plus_4_weeks", "offset": 0 },
                  "end_day": "12/01", "season_year": { "base": "start_date_plus_4_weeks", "offset": 0 },
                  "calendar_year": false, "start_moved_4_weeks": true,
                  "unselected": { "start": "18/01", "start_next_year": true, "start_weekday": null,
                                  "end": "14/12", "end_next_year": true, "end_weekday": null,
                                  "end_day": "01/01" } },
  "transfers":  { "rules_id": 4,
                  "windows": [ { "open": "11/12", "open_moves_to": "thu", "close": "08/11", "close_moves_to": "sat" } ],
                  "loans": { "mode": "always" }, "loan_end": "any_time", "loan_period": "month_plus_3",
                  "free_transfer": true, "work_permit": null, "signing_limits": null },
  "squad":      { "foreigners_squad": 3, "non_eu_squad": null,
                  "foreigners_named": { "reserve": null, "default": 2 }, "non_eu_named": null, "age_rule": null,
                  "cup_tied": { "mode": "every_competition", "except": ["friendly", "reserve"], "code": 4 },
                  "late_signing": null, "contract_type_5_plays": false },
  "discipline": [ { "id": "national", "rule_set": 6, "scale": 5, "mode": "per_yellows", "params": { } } ],
  "banned_dates": [ { "date": "25/12" } ],
  "key_row":    11
}
```

- **Discipline at the nation** (decision 9): the disciplinary bodies live here (§8.4); the competition points to the body's `rule_set`.
- **Season** (decision 10): the `create_*_comps` one wins, what the game really uses.
- `key_row`: the row of the 35-row key-nation table the nation binds to (decision 14: in the first phase the table stays fixed and the hub only points).
- **A playable nation created in the hub**: `"playable": true`, with `competitions` (its competitions, by `id`), the `roles`, the season and the rules; the clubs come from the database (`clubs`, by ID and name, or all of the nation's in the database). The nation must exist in the database (`identity.db`); the hub does not create a nation in the database. The new nation works through the roles (§5), with no new code, and all its competitions are played by the hub (§3.5).
- **A competition of the library that is not in the nation's list** (`spa_lower`, the Tercera, of which the original has only the name) is created when the player's file of the nation has it in `competitions` and the hub plays it (§3.5).
- **`like`**: the nation of the original game this one takes the rest from (`"like": "bel"`). What the file does not say of the season, the transfers, the squad and the discipline is as in that one; what is that one's alone (the identity, the roles, the competitions, the key row, the variants, the presets) does not come. It goes member by member, as in any file (§1): of a block the file has, what it does not say is as in that one too, and only a list comes whole.
- **`lower_divisions_name`**: the name of the choice, beside the nation on the screen of the leagues, that also loads the competitions marked `"extra_division": true` (`{ "pt": "Sub-20", "en": "Under 20" }`). Without it only the six nations of the original with an extra division have the choice.
- **`clubs_abroad`**: the clubs of one nation that play the leagues of another.

  ```json
  "clubs_abroad": [ { "clubs": [ "FC Vaduz", "FC Balzers" ], "league_of": "sui", "cups_of": "Liechtenstein", "continental_places_of": "Liechtenstein" } ]
  ```

  In the national cups they enter those of `cups_of`, and not those of the nation of the league. In the continental cups they take the places of `continental_places_of`. In both, the place that would be theirs by their position in the league is the next one's in the table. Without one of these two members they are of the nation of the league in that. It holds in the competitions the hub plays; the ones of the game's code count a club by its nation in the database. The member may be in the file of either nation.
- **`club_swaps`**: clubs that change divisions, two by two: each one has the place of the other when the career begins.

  ```json
  "club_swaps": [ { "clubs": [ "Esporte Clube Juventude", "Sport Club do Recife" ] }, { "clubs": [ "Bangu", "América (RJ)" ], "state": true } ]
  ```

  The change is made in the database before anything else, in the order of the list, and the lists of clubs of the leagues (`entrants[].clubs`) follow it. The section of a division goes with it. `"state": true` changes the places in the state leagues, and not in the national divisions. The clubs picked one by one for a cup stay as they are. With a club the database does not have the pair is left out, with a line in `ddraw.log`.
- Also in the nation: `calendar_roles` (no Sunday games, Christmas, registration deadline, reserves), `national_team_dates` (the national-team dates, when they are not the original game's: §4.1), `competition_count` and `key_row`.
- Outside the hub for now (decision 12): match-engine factors, wages and offer caps by nation. The Tweaks' AI loans stay in the Tweaks (decision 13).

The engine reads the `season`, `transfers` and `squad` blocks of each nation (`rust/src/motor/central_transfers.rs`), with these rules:

- **Null is "no limit" or "never". An absent member is the original's.**
- **Only what the player's file changes** of the original goes in, member by member (§9), with a line in the log for each. A changed member the game does not read shows in the log too.
- **A value that cannot be used** (a negative number, a date that does not exist, an unknown member or competition) is left out, with a line in the log, and the original holds.
- **The game's options still hold.** With one of them on, its value holds, and what the file changes goes over it.
- The weekdays are `"mon"`, `"tue"`, `"wed"`, `"thu"`, `"fri"`, `"sat"` and `"sun"`: the date moves to the nearest one, three days at most. Null: the date does not move.

### 8.1 The season (`season`)

| Member | What it is |
|---|---|
| `start`, `end` | the first and the last day, `"dd/mm"` |
| `start_weekday`, `end_weekday` | the weekday each date moves to |
| `start_year`, `end_year`, `season_year` | the year of each date and of the season: `{ "base": "game", "offset": 1 }` is the game's year plus 1; the other bases are `"start_date"` (the year the career started), `"start_date_plus_4_weeks"` (the year of that date four weeks later) and `"fixed"`, with `"year"` |
| `end_day` | the day the nation's season turns over: a league with matches to play on it starts another season only in the next year, and the validator refuses one that goes past it |
| `calendar_year` | the season fits in one year; it holds with or without a league of the nation in the career |
| `start_moved_4_weeks` | the career's start date is counted four weeks later (Brazil) |
| `unselected` | the dates of the nation without a league in the career: `start`, `end`, `end_day`, the weekdays, and whether each date is of the next year (`start_next_year`, `end_next_year`) |

A season of fewer than 28 days or more than 500 is left out. Finland's and Norway's have a year more: the first one ends a year later in the original too.

### 8.2 The transfers (`transfers`)

- `rules_id`: the number of the nation's rules in the exe (1 to 27). An edited file does not change it.
- `windows`: the windows, in order, with `open`, `close` and the weekdays (`open_moves_to`, `close_moves_to`). An empty list: always open (Denmark and Sweden). Up to 12. The routines of some nations count the windows by position, and those need a minimum: 2 in Argentina, France and Italy, 1 in Belgium, Germany and Norway.
- `loans`: when a club of the nation may take a player on loan. It is the mode (`"always"`) or an object with the `mode` and the limits. The modes: `always` and `window_only` (only with a window open), and the names of the original's rules, `england`, `finland`, `ireland`, `italy`, `scotland` and `spain`. Any nation may use any mode and any limit of the table.

| Member of `loans` | What it is |
|---|---|
| `window_only` | only with a window open; without it, the mode's holds (yes in `window_only`, `england`, `finland` and `spain`) |
| `windows` | only with one of these windows open, counted from 1 |
| `per_season` | how many loans a club takes in a season |
| `season_reset` | the day the season's count goes back to zero; without it, `"20/06"` |
| `max_other_on_loan` | refuses when the club already has more than this number of players of other clubs on loan (1 in England: two at a time) |
| `same_division` | whether clubs of the same division may; takes a value by competition, the division |
| `same_division_after_league_matches` | between clubs of the same division, not after more league matches than this |
| `serie_c_max_on_loan` | how many players on loan a Serie C club has; Italy only |
| `ai_days`, `ai_months` | the days of the year (counted from 0) and the months (1 to 12), `[from, to]`, in which the computer's clubs ask for loans |
| `refusal` | the reason for the refusal outside the window; only 9 |

- `loan_end`: when a loan may end. `any_time`; `window_only` (only with a window open, or with one of the `windows`); `june_or_windows` (in June, or in the `windows`); `not_between` (not between `from` and `to`); `not_before_end` (the owner does not call the player back).
- `loan_period`: the months in which the loan may end. `next_month_to_season_end` (from the next month to the month the season ends), `season_end_month` (only the month the season ends), `month_plus_3` (from the third month to the season's end), `month_plus_3_clamped` (the same, with the first month never after the last), `england` (under `under_age` years and after the day `after`, as `next_month_to_season_end`; otherwise `months` months) and `scotland` (under `under_age` years, to the season's end; otherwise `others_months` months).
- `free_transfer`: whether a player leaves for nothing at the end of his contract before FIFA's new rules. After them, everybody does.
- `work_permit`: null or false, the nation asks for no work permit; `true`, it does; `"db_region_uk_and_ireland"`, it does when the database puts the nation in the UK and Ireland region (the original's rule).
- `player_value`: what the clubs of the nation put on a player, in % of the usual value, from 10 to 500. Without it the game's own holds: the whole value, except in France (80%), in Portugal (from 30% to 90%, less for the cheap ones) and in South Korea (25%, and only half of what goes over 125,000 and over 250,000 pounds). With 100 the value is the whole one in these three too.
- `signing_limits`: the limits of the restricted window of Argentina (`max_signings`) and of France (`max_purchases` and `max_free`). `null` takes the limits off, also those of Belgium, Germany, Italy and Spain, which have no number. Only these six nations have such limits; the other members describe the code, and the engine does not read them. A limit goes with the position of the window (the second one in Argentina, Belgium, France and Germany, the third in Belgium and Italy), whatever its dates; Spain's hold in all of them.

The game's texts that say the number ("five players in a season") say the edited file's.

### 8.3 The squad (`squad`)

| Member | What it is |
|---|---|
| `foreigners_squad` | how many foreigners a club has; takes a value by competition, the club's division |
| `non_eu_squad` | how many players from outside the European Union a club has; takes a value by competition, the club's division (`{"bel_first": 4, "default": null}`); only in Europe, Spain excepted |
| `foreigners_named`, `non_eu_named` | how many foreigners, and how many from outside the European Union, a club names in a match, starters and substitutes; takes a value by competition |
| `age_rule` | at most `over` named players over the age `age`; `over` takes a value by competition. `reserves` is the rule of the reserve matches; `reserves_of_premier_clubs`, of the reserve matches at home of the top division's clubs (`roles.top_league`). In a reserve match the first one there is holds: the top division clubs', the reserves', the general one. `"read_by_engine": false`: the original stores this limit, but no routine reads it; if your file gives another one, it holds |
| `cup_tied` | a player who already played the competition for another club does not play: `none`, `every_competition` (but those of `except`), `listed` (only those of `competitions`) or `listed_for_rounds` (only up to `rounds` rounds after the last one he played). `code` is the reason the game shows |
| `late_signing` | whoever came after the end of the first window does not play (`after_first_window_close`, with the reason `code`), nor whoever came fewer than `arrived_days_under` days ago (with the reason `arrived_code`) |
| `contract_type_5_plays` | a player on trial (a contract of type 5) plays official matches |
| `foreigners_outside_top` | Turkey only: how many foreigners a club outside the top division has; takes a value by competition, the club's division |
| `foreigners_signing` | Japan only: how many foreigners a club may have when it signs |
| `non_eu_squad_by_division` | Portugal and Spain only: the `non_eu_squad` by division |
| `not_foreign` | the nations (§8.7) whose players are no foreigners here, by the first nationality or the second; `null`: only the ones from here |
| `clubs_sign_only` | the clubs that sign only players of certain nations; `null`: none |
| `naturalisation` | who gets the nationality of the nation by the years at one club; `null`: nobody |
| `not_counted` | who does not count in a limit: in `non_eu`, the nations (§8.7) whose players count as if they were of the European Union; `null`: nobody |
| `extra_slots` | places besides the limit of foreigners of the squad and of the match, for those of certain nations; `null`: none |

A match applies a single limit of named players, the first there is in this order: from outside the European Union, foreigners, age.

**Who is no foreigner.** `not_foreign` holds in all that the game asks about foreigners: the limits of the squad and of the match, the wage, the reputation the club sees, the search, the press. In the original they are the British and the Irish among themselves, Australia with New Zealand and the Ukrainian in Italy. A Basque counts as a foreigner in Spain; its file brings the fix ready, the option `basque_not_foreign`, which holds by itself in the careers with a competition of the hub (§7):

```json
"squad": { "not_foreign": [ { "db": "Pays Basque" } ],
           "clubs_sign_only": [
             { "clubs": [ "Athletic Club de Bilbao", "Athletic Club de Bilbao B" ], "nations": [ { "db": "Pays Basque" } ] },
             { "clubs": [ "Real Sociedad C.F." ], "nations": [ { "db": "Pays Basque" } ], "applies_to": "nationals" } ] }
```

**Clubs that sign only some.** Each item of `clubs_sign_only` says the clubs (`clubs`), the nations (`nations`, §8.7) and whom it holds for: `"everyone"` (the default), every player has to be of one of these nations, by the first nationality or the second; `"nationals"`, only the ones of the club's own nation, and a foreigner is free. In the original they are the 23 Basque clubs and Real Sociedad. The list comes whole: a club that leaves it signs whom it likes.

**Naturalisation.** Once a year (on 11 April), who has been at one club for `years` years gets the nationality of the nation as the second one, and counts as a foreigner there no more. It holds for players and staff. Nothing happens to who has two nationalities already, to who has no club, nor to the one the database does not say when he came.

```json
"squad": { "naturalisation": { "years": 10, "eu_too": true, "country_of": "stadium",
  "by_origin": [ { "nations": [ "hispanic_america", "Andorra", "Brazil", "Philippines", "Portugal" ], "years": 2 } ] } }
```

| Field | What it is |
|---|---|
| `years` | the years at the club, from 1 to 50, counted from the day he joined it; `null` is never |
| `by_origin` | other years by the nationality he has (§8.7): the first line that has it holds; `null` is never |
| `eu_too` | `false` (the default, as in the original): in a nation of Europe, who is of the European Union stays as he is, for he has no need of it to play. `true`: he too |
| `country_of` | of which nation: `"club"` (the default), the club's in the database; `"stadium"`, the one of the city of its ground, for a club of one nation that plays in another |

In the original they are 2 years in Spain and Portugal, 10 in Italy, Finland and Russia, 5 in the rest of Europe and never outside it. A nation whose file does not say `naturalisation`, or that has no file, follows the rule of the `world` (§8.8). The nationality by the work permit, in the British Isles, and the one of the renewed contract, in Portugal, go on as the game's.

**Who does not count in the limits.** `not_counted.non_eu` takes out of the limit of players from outside the European Union, in the squad and in the match, who is of one of the nations, by the first nationality or the second. He is still a foreigner, and still needs a work permit where one is asked for. In the original Germany counts no European, Italy counts nobody, and Denmark does not count those of Iceland, Norway and Liechtenstein. `extra_slots` gives places more: the first foreigners of those nations, as many as `count`, count neither among the `foreigners_squad` nor among the `foreigners_named`.

```json
"squad": { "not_counted": { "non_eu": [ "cotonou" ] },
           "foreigners_named": 3, "extra_slots": [ { "nations": [ "afc" ], "count": 1 } ] }
```

**Bench.** `subs_named` (on the bench) and `subs_used` (substitutions), from 0 to 9, hold in every competition of the country that has no number of its own (§3.1), in every year: in `variants` they are not read.

The other members (`b_teams`, `reserve_squads`...) describe the code, and the engine does not read them: the editor shows them without letting them be changed.

### 8.4 Discipline (`discipline`)

`discipline` is the list of the disciplinary bodies: a nation's in its own file; those of FIFA, UEFA, CONMEBOL, the AFC and the OFC in `world.json`. The competition points to the body by its `rule_set` (`constructor.discipline`). An example from the library, the German league:

```json
{
  "id": "league", "name": "germany_league", "rule_set": 13, "scale": 7, "slot": "league",
  "rules": { "league": 13, "cup": 14, "continental": 1 },
  "mode": "per_yellows",
  "params": {
    "counted": "one_per_match", "counted_with_red": true,
    "when": "crossed", "bans": [], "then": { "from": 5, "every": 5, "matches": 1 },
    "amount": "since_last", "starts": 0,
    "red": { "matches": 1, "offence_ban": { "starts": 7 }, "straight_in_both": true },
    "reason_of_both": "red", "new_season": "clear", "warning": null
  }
}
```

In words: each match with a booking counts one, and every 5 the player misses a match. A red card bans him for one match at once, and the ban for the offence starts seven days later. A straight red bans in the league and in the cup.

**What is edited:** `scale`, `mode` and `params`. `rule_set`, `slot` and `rules` say which body of the code this is and in which competitions the ban holds: the code's stay. **A body without a `rule_set` is the hub's own**, for a nation created in the hub (or a body more in one of the game's): the engine creates it and gives it a number, and a competition of that nation points to it by its `id` (`"discipline": "national"`, `"league"`, `"cup"`). The bodies that come with `like` are of this kind. A nation's body only exists with that nation's league selected, in the background too: a competition that points to the body of a nation left out of the game has no discipline, and no card bans.

**Cards of the competition alone (`"own"`).** A competition the original does not have counts its own cards, saying nothing or with `"constructor": {"discipline": "own"}`: its yellow cards do not add up with the league's or the cups', who is banned in it plays the others, and the other way round. To add up with the country's, as before, the file names the body: `"national"`, `"league"`, `"cup"` or the number. A competition of the original stays with its body, unless the file says `"own"`.

- **The rule** is the one of the competition's member `discipline`, one object alone, as an item of a nation's list (`scale`, `mode` and `params`, all three). Without it, the one of the country's cups (a league: of its league); between nations, the continent's; where there is none, a plain one: a match out for every two with a yellow card, and one for a red card. A rule that does not hold together is left out, with a warning, and the same order holds.

```json
"constructor": { "discipline": "own" },
"discipline": { "scale": 7, "mode": "per_yellows", "params": { "counted": "one_per_match", "counted_with_red": true, "when": "crossed", "bans": [],
  "then": { "from": 3, "every": 3, "matches": 1 }, "amount": "since_last", "starts": 0, "red": { "matches": 1, "offence_ban": null },
  "reason_of_both": "count", "new_season": "clear", "warning": null } }
```

- **The player's four places.** A player's record has room for four bodies alone (the league, the country's cups, the continent and the world), and two on one place tread on each other. A competition's body uses none: it finds the player in its own list.
- **Its new season** is the competition's, on the day it starts again, and not the country's.
- **Bookings wiped on the way.** `"wipe_bookings": true` in a stage, or in a round of a knockout, wipes the yellow cards (and the points, in a body that counts by them) of the players of the clubs that reach it: in the Champions League, in the round of the semi-finals; in a state championship, in the stage after the table. It is done the day after the last match of the round before, once a season, and who is banned already serves it. With `"own"` they are the cards of this competition alone; in one that adds up with others (the cups of the country, UEFA's), it wipes the ones those players have in all of them, as the original does before the quarter-finals of the Champions League. In a competition of national teams, everyone's.
- **The bans of one stage** (`bookings` in the stage): a table of its own, with the `bans` and the `then` of the body's rule (below), in the place of the body's; the red card and the rest stay the body's. The third booking that bans in a play-off, when in the league it is the fifth: `"wipe_bookings": true, "bookings": { "then": { "from": 3, "every": 3, "matches": 1 } }`. UEFA's qualifying rounds, at 3 and at 5: `{ "then": { "from": 3, "every": 2, "matches": 1 } }`. The count is the body's: without `wipe_bookings`, the bookings of before count. It is for a body that counts yellow cards or points, not for France's, which looks at the last matches.
- **The limit.** The number of a body goes up to 127: 43 are the game's and the next ones of the nations created in the hub. With no number left, the last competitions add their cards up with the country's (or the continent's), and the log says which: `central: eng_x_cup: there are 128 ruling bodies already: its cards count with the ones of its country or continent`.
- **What the player sees:** the news of the ban and the line "Bans" of the player's page of injuries and bans say the name of the competition ("2 match Taça Boreal ban"), or that he is one yellow card away from a ban in it. The screen does not count the cards, as in the original.
- **A game saved** before this, where a new competition said nothing, goes on adding up with the country: the career goes on as it began.

**What the engine does with the file:**

- A body whose rule is the original library's keeps its own routine in the code.
- A body whose `scale`, `mode` or `params` the player's file changes follows the file's rule in place of the routine: for the cards of each match, for the warning that one more booking bans and at the new season. The `ddraw.log` says what changed: `central: nation:ger discipline league: params.then.every 2 (code 5)`.
- A rule with a value that does not fit (a number out of range, an unknown name, a missing or an extra field) is refused whole and the code's stays. The log says why: `central: nation:ger discipline league: params.then.every 0 is not a whole number from 1 to 250: the code's rule holds`. A field in the wrong place refuses it too: `starts` goes inside `params`, not next to it. A `discipline` that is not a list and one inside `variants` are left out, with a line in the log: the rule is the same in every season.
- The list holds whole, as every list does (§4), and each body comes with all its fields, the ones that do not change too. A body left out of the list keeps the code's rule.
- The game's options still hold for what the file does not change. With the packs in which the English ban (Saturn v3 and the yearly ones) or the Irish one (Saturn v1) starts on the same day, an edited rule starts on the same day too, unless the file changes `starts` or `mode`.

#### The modes

| `mode` | What it counts | In the library |
|---|---|---|
| `per_yellows` | the yellow cards | all the others |
| `points` | points per card | Denmark, the Scottish league, the United States and Northern Ireland |
| `match_window` | the booked matches among the last ones | France |

#### The count and the table of bans (`per_yellows` and `points`)

| Field | What it says |
|---|---|
| `counted` (`per_yellows`) | how many bookings of a match count: `one_per_match` (one, even with two), `all` or `single` (only a match with exactly one) |
| `counted_with_red` (`per_yellows`) | whether the bookings of a match in which he is sent off count |
| `booking_points` (`points`) | the points of each booking, a quantity from 0 to 200; a red card's are in `red.points` |
| `bans` | the bans, from the lowest to the highest: `{ "at": 5, "matches": 1 }` is the total of the count at which it comes (up to 250 bookings or 1000 points) and the matches (0 to 40) |
| `bans[].take_off` | how much the ban takes off the count; `"all"` takes it all |
| `bans[].before`, `bans[].until` | the last day it holds: `{ "date": "01/03", "year": 1 }` or `{ "nth": 2, "weekday": "sun", "month": 4, "year": 1 }` (the second Sunday of April). `year` counts from the season's year (0 to 2). With `before` the day itself is out; with `until` it is still in. Out of its days it is as if it were not in the table: when the rule gives only the highest one, the one under it comes |
| `bans[].amount` | the number its text shows (0 to 127), when not the one of the rule's `amount` |
| `then` | the bans past the last one of `bans`: `{ "from": 14, "every": 3, "matches": 3 }` comes at 14, 17, 20... `more` adds matches each time (Greece: 3 bookings give 1 match, 6 give 2, 9 give 3); `take_off` works here too; `null` is none |
| `when` | which bans of the table a match gives. `crossed`: every one the count reached in this match. `exact`: only the one of the total where the count stopped (from 4 to 6, the one at 5 does not come). `highest_crossed`: only the highest of those reached in this match. `highest_held`: the highest the count reaches, at every match with a card, even if it came before. `while_held`: the same, repeated while the count reaches one; all of them need `take_off` |
| `amount` | the number the ban's text shows: `since_last` (how many since the ban before it in the table), `at_ban` (the total at which it comes) or `after_match` (the count after the match). Above 127 the text shows 127, the highest number the news reads |
| `wraps_from` (`per_yellows`) | England's, a defect of the original kept as it is: with this count or more before the match, the ban is not the next one of the table but the one of the line given by the remainder of the count divided by the number of lines (15 bookings and 5 lines: the first); it comes at any booking where the count reaches its total. Only with `bans`, without `then` and with `crossed` |
| `clean_matches` (`per_yellows`) | Ireland's: `{ "matches": 5, "take_off": 1 }` takes one booking off the count at the fifth match in a row without a card and at each one after it (`matches` from 1 to 5) |
| `grows_with_seasons` (`points`) | the Scottish league's: one more match for each points ban he already had this season and in the last N (0 to 2), up to 7 of each. Always together with `"new_season": "roll_bans"` |

#### The window of matches (`match_window`)

`window` is how many of his matches count (1 to 10, this one included), `booked` how many with a booking ban him and `matches` for how many matches (1 to 40). The ban waits for the day of `starts`, and the count starts again from zero. `red.offence_ban.starts` must be equal to `starts`, because the waiting bans come out in the order they went in.

#### The red card (`red`, in the three modes)

| Field | What it says |
|---|---|
| `matches` | the matches at once, a quantity from 0 to 40 |
| `offence_ban` | the ban for the offence, which adds to the other one and waits for its day: `{ "starts": 7 }`; its length comes from the offence and the `scale` (below). `from_offence`: only from this offence code on. `from_red`: only from this red card of the season on. `null`: none |
| `starts` | when the ban of a match with a red card starts, if not the rule's `starts` |
| `per_earlier_red` | more matches for each red card he already had |
| `more_from_red` | `{ "red": 3, "matches": 1 }`: one more match from the third red card on |
| `straight_in_both` | `true`: a straight red bans in the league and in the cup |
| `points` (`points`) | the points of a red card, a quantity from 0 to 200 |
| `league_points` | only the Scottish cup's: the points the red card puts on the league's count; if the league bans him for them, the cup's ban does not come, and the league's starts as that of a match with a red card (its `red.starts`) |

`reason_of_both` says which reason the text gives when the same match brings a red card and a ban of the table: `count` (the count) or `red` (the red card).

#### When it starts, the new season and the warning

- `starts`: a number of days from today (0 to 365; 0 is today); `{ "next": "thu" }`, the first Thursday after today; `{ "from_today": "mon" }`, the first Monday, today included; or `{ "day_of_month": 15 }`, the next 15th (1 to 28, today included). The weekdays are `mon`, `tue`, `wed`, `thu`, `fri`, `sat` and `sun`.
- `new_season`: what the new season does with the counts. `clear`: all back to zero, but the last matches (`clean_matches` and `match_window`) of a player who is banned that day. `keep` (FIFA's; only `per_yellows`): all kept, the red cards too. `clear_points` (Northern Ireland's; only `points`): the points and the red cards back to zero. `roll_bans` (the Scottish league's; only `points`): the same, and the number of points bans moves to the season before, once a year, even when the body serves several competitions. In all four, a ban being served goes on. `match_window` only has `clear`.
- `warning`: the warning that one more booking bans. `null`: what one more booking would bring that day (in points, the one of the lightest offence), with the matches of the ban that would come. An object changes what it needs to: `matches`, the matches the warning says (1 to 40); `up_to`, only up to this count; `from` with `every`, at this count and every so many, in place of the calculation; `by_table`, `true` to go by the totals of the table alone, without the last days and `wraps_from` (it is the original's warning in England); `silent`, `{ "under": 5, "from": "12/04", "to": "20/06" }`, nothing under this count on these days, which may go over the new year (from `20/12` to `10/01`) and are a common year's: in a leap year, from March on, they hold one day earlier, as in the original; `in`, another warning in a competition, by its `id`: `{ "por_second_b": { "from": 2, "every": 3 } }`.

#### Quantities and offences

Where the table says quantity, a number fits, or one of these lists:

- `{ "by_bookings": [24, 24, 9] }`: by the bookings of the match. The first value is for none (a straight red), the second for one (a booking and then a straight red), the third for two (the second yellow card); the last one holds from there on.
- `{ "by_offence": [ { "from": 0, "value": 2 }, { "from": 4, "value": 3 } ] }`: by the offence code, each value from its code on; below the first one, the first one's holds.

The offence codes, from the match engine:

| Code | Offence |
|---|---|
| -1 | none: the red card for a second yellow |
| 1 | kicking the ball away |
| 4 | holding, obstruction, pushing |
| 5 | dissent, diving, an elbow, spitting, squaring up |
| 7 | a trip or a foul tackle |
| 8 | abusing the referee |
| 9 | the last man's foul |
| 10 | a two-footed tackle |
| 11 | a punch, a headbutt or a kick |
| 12 | assaulting the referee: it has a judgement of its own and does not reach the body |

The ban for the offence (`offence_ban`) exists only for these codes, and never for a second yellow. Its length in matches, by the body's `scale` (0 to 20):

| Code | Matches |
|---|---|
| 9 | none up to 2; 1 from 3 to 7; 2 from 8 to 14; 3 from 15 to 20 |
| 10 | none up to 2; 1 at 3 and 4; 2 from 5 to 8; 3 from 9 to 12; 4 from 13 to 16; 5 from 17 to 20 |
| 11 | 4 + `scale` × 8 / 20, from 4 to 12 |

#### Examples

| Change | What to edit |
|---|---|
| The first English ban at the third booking | `eng`: `params.bans.0.at` 3 |
| A ban every 2 bookings in the German league | `ger`: `params.then` `{ "from": 2, "every": 2, "matches": 1 }` |
| Every booking bans in the UEFA cups | `world`, body `uefa`: `params.then` `{ "from": 1, "every": 1, "matches": 1 }` |
| Three matches for a straight red, one for a second yellow | `params.red.matches` `{ "by_bookings": [3, 3, 1] }` |

### 8.5 The menus of competitions (`menu` of a nation, `menus` of the `world`)

The Competitions menu of the bar and the "other competitions" button of a competition's screen list a nation's competitions in the order the game sets them up. The nation's file may give another order, with submenus, lines and other texts (`central-base/src/menu.rs`, `rust/src/motor/central_menu.rs`).

```json
"menu": [ "bra_nat_first", "bra_nat_second", "-", { "comp": "bra_cup", "label": "Copa do Brasil" },
          { "menu": { "pt": "Estaduais", "en": "State Championships" }, "items": [
            { "menu": "Rio", "items": [ { "comp": "bra_reg_rio", "label": "Série A" } ] }, "bra_reg_sp" ] },
          { "comp": "bra_reg_north", "hidden": true } ]
```

| Row | What it is |
|---|---|
| `"id"` or `{ "comp", "label" }` | a competition, by its short name or by the text of `label` |
| `{ "menu", "items" }` | a submenu, with its name and its rows; there may be others inside |
| `"-"` | a line between two rows |
| `"hidden": true` | the competition is played and does not show in the menus |

- **The text** is one, or `{ "pt", "en" }`: the first with the game in Portuguese, the second in any other language.
- **What the file does not name comes at the end**, in the game's order: no competition goes from the screens unasked. One this career does not have, and a submenu left with none, do not show. The nation's awards stay after them all.
- **A long menu:** the screen shows 28 rows, and a menu that does not fit in it does not open. In a nation's, which has the awards after them, from the 26th on they go into a submenu "..."; a submenu takes the 28 whole. The lists of nations, which the game cuts in two, go in three parts or more when one of the halves does not fit.
- **In the `world` file**, `menus` has the same for the competitions between nations (`world_cup`, `international`, `world_clubs`, `uefa`, `conmebol`, `concacaf`, `afc`, `caf` and `ofc`) and, in `main`, the list of all the menus: its rows are nations, by `id` or with `{ "nation", "label" }`, and the menus between nations, by name or with `{ "group", "label" }`. The game has no menu of Africa (`caf`): a new competition of it shows in the one of the world's clubs (`world_clubs`).

```json
"menus": { "main": [ { "menu": "South America", "items": [ "bra", "arg", "conmebol" ] }, "-", "world_cup" ],
           "conmebol": [ { "comp": "conmebol_libertadores", "label": "Libertadores" } ] }
```

- **`league_groups`**, in the `world`: buttons over the list of leagues of a new career. Each makes all the leagues of the group playable; when they already are, none of them. The group says the nations (`nations`) or the continent (`continent`: `uefa`, `conmebol`, `concacaf`, `afc`, `caf`, `ofc`, or `fifa` for all) and the text of the button (`label`); a continent without a text has its name in the game. After the last one comes the count of the leagues chosen. Without this member the screen is the game's.

```json
"league_groups": [ { "continent": "conmebol" },
                   { "label": { "pt": "5 maiores da Europa", "en": "Top 5 Europe" }, "nations": [ "eng", "spa", "ita", "ger", "fra" ] } ]
```

- **The menus change nothing of what is played.** So the ones in the `central` folder hold in a career in progress too; a file that is no longer there leaves the ones of the save.

### 8.6 The second teams (`b_teams`)

```json
"b_teams": { "pairs": [ [ "Club Brugge", "Club NXT" ], [ "RSC Anderlecht", "RSCA Futures" ] ],
             "never_above": "first_team", "falls_with_first_team": true, "in_cups": false,
             "first_team_without_league_takes_the_place": true }
```

The nation says which club is the second team of which (`pairs`: the first team and the second, by name or with `{"name", "aliases"}`), or `"database"`, the pairs the game knows, of Germany, Portugal and Spain. A pair with a club the database does not have is left out, with a warning. Each rule holds when nothing is said, and is turned off with `false` (`never_above`, with `null`):

- `never_above`: a second team never plays in the division of its first team, nor above it. One that would go up there does not, and the place goes to the next club; one the database has beside its first team, or above it, begins the career below.
- `falls_with_first_team`: when the first team comes down to the division of the second, the second goes down too, and the best of the relegated there stays.
- `in_cups`: `false` leaves the second teams out of the cups of the country. The hub then plays the cups, each as its file says (§3.5).
- `first_team_without_league_takes_the_place`: on the first day, a first team the database left out of the leagues plays in the place of its second one.

**By the name.** A database has more second teams than the files say. The game also takes for a second team the club whose name is that of another club of the same country with a mark at its end: the ones of a youth team (`U21`, `Sub-20`, `B`, `II`...; §3.3) and `2`, `3`, `III`, `C`, `Res` and `Reserves`. Such a club, with no pair, stays out of the cups as the others do, does not enter a division that bars second teams and does not go up from where they never go up. As its first team is not known, `never_above` and `falls_with_first_team` do not hold for it.

**In the cups.** In a country that has a file in the hub and says nothing of `b_teams`, the second teams stay out of the cups of the country, as with `in_cups: false`. No second team enters a cup between nations. A club that the file of a cup names among its entrants always enters.

The rules hold in the leagues the hub plays (`"engine": "data"`). The pairs hold in the whole game: the two clubs lend players to each other, as the ones the game knows.

### 8.7 The lists of nations

Where a rule asks for nations (`not_foreign`, `nations`...), the list has, in any mix:

| Item | What it is |
|---|---|
| `"spa"` | the nation of the file with that `id` |
| `"Andorra"`, `{ "db": "Pays Basque", "aliases": [ ... ] }` | the nation by its name in the database, for the ones without a file. One the database does not have is left out |
| `"uefa"`, `"conmebol"`, `"concacaf"`, `"caf"`, `"afc"`, `"ofc"` | every nation of the continent |
| `"eu"` | the ones the database marks as of the European Union |
| `"everyone"` | all of them |
| `"nordic"` | a group of the `world` file (`nation_groups`) |

A word in small letters that is none of these is an error.

**The groups** are in one place, `world.json`, and any file cites them. The library brings `hispanic_america`, `central_america`, `caribbean`, `mercosur`, `lusophone`, `nordic`, `efta`, `eea`, `british_isles`, `former_yugoslavia`, `commonwealth`, `arab` and `cotonou` (the nations of Africa, the Caribbean and the Pacific of the Cotonou agreement). A group may cite another. The player's file adds his own or puts another list in the place of one of these:

```json
"nation_groups": { "nordic": [ "Denmark", "Faroe Islands", "Finland", "Iceland", "Norway", "Sweden" ], "north": [ "nordic", "Estonia" ] }
```

### 8.8 The rules of the world (`world`)

The player's `world` file changes these rules too, which are of no nation alone. As in every file, only what is not as in the original goes in, with a line in the log.

**`naturalisation`**: the rule of the nations whose file does not say it (and of the ones without a file), with the fields of §8.3, and in `nations` the ones of others, each with its nations in `of` (the first that has the nation holds; what it does not say is as in the general rule, but for `by_origin`). What the nation's own file changes comes before.

```json
"naturalisation": { "years": 5, "eu_too": true, "country_of": "stadium",
  "nations": [ { "of": [ "China", "Kuwait", "North Korea" ], "years": null },
               { "of": [ "Mexico" ], "years": 5, "by_origin": [ { "nations": [ "hispanic_america", "Brazil" ], "years": 2 } ] } ] }
```

**`suspended_nations`**: the nations out of the competitions between nations.

```json
"suspended_nations": [ { "nation": "Russia", "from": 2022, "until": 2025, "clubs": true, "national_team": true } ]
```

| Field | What it is |
|---|---|
| `nation` | the nation, by its file or by its name in the database |
| `from`, `until` | the first and the last season it is out of, by the year it starts in; without them, always |
| `clubs` | its clubs enter no continental cup; without it, so |
| `national_team` | its national team enters no tournament of national teams; without it, so |

The competitions stay full, with others in the place:

- **UEFA's cups:** the nation goes to the end of the order of the coefficients and has no place. The ones below go up a rank, with its places. The one left over goes to the first of the nations with the fewest places.
- **The Libertadores:** each of its places goes to the nation with the fewest that has a club for it. If it is the holder, the holder's place too.
- **The other club cups of the game:** the club of the highest reputation of the continent that is out comes in, first those of nations with no club in it yet.
- **A competition of the hub without a nation** (`identity.nation`): its clubs go out of every source, and the places are filled as ever (§3.3).
- **National teams:** in the qualifiers and the tournaments of the game, the best national team of the continent that would be out comes in. When there is none left, the groups of the European qualifiers have one team fewer, and the tournament that needs them all (the Copa América) looks in North America. If not even that does, the team stays in, and the log says so. The Olympic Games do not change.

A suspension holds for the places and the draws that come next: who is in a competition already goes on in it.

**`registration`**: the lists of players.

```json
"registration": { "european": { "limit": 30, "free_up_to_age": 21, "january_signings": true }, "national_squad_finals": 26 }
```

| Field | What it is |
|---|---|
| `european.limit` | how many players a club registers in the European cups, from 18 to 40 (25 in the original); it holds for the player's club and for the computer's |
| `european.free_up_to_age` | who is not older plays without being registered (19) |
| `european.january_signings` | `true`: the Champions League has no list, and who came in January plays |
| `national_squad_finals` | how many players a national team takes to the finals of a tournament, from 22 to 26 (23) |

The list is made three times: before the qualifying rounds (with 9 reserves at the most), before the groups and after them. The change holds from the next one on.

**`money`**: `prize_multiplier` multiplies every prize of a competition, from 0.01 to 100. `rates_per_pound` says how much of each currency a pound is worth. The game keeps its money in pounds, so a rate changes only what the screen shows. The currencies are the 26 of the game: `GBP`, `EUR`, `USD`, `ARS`, `AUD`, `BRL`, `CHF`, `DKK`, `HRK`, `JPY`, `KRW`, `NOK`, `PLN`, `RUB`, `SEK`, `TRL` and the ones the euro took the place of. The escudo (`PTE`) is counted by the thousand.

```json
"money": { "prize_multiplier": 1.5, "rates_per_pound": { "EUR": 1.16, "USD": 1.35, "BRL": 6.93 } }
```

**`national_ranking`**: how the points of the ranking of the national teams are counted. `"mode": "original"` is the game's. `"elo_600"` is FIFA's since 2018: after each match, the points of each side change by the weight of the match times the difference between the result and the one the points of both made expect, on a scale of 600. A win is 1, a draw 0.5, a win on penalties 0.75. In the knockout of the finals, who loses loses no points. The Olympic tournament does not count. The positions change on the 18th of each month, as in the game. The points at the start are the database's (the FIFA coefficient of each nation): in a database of today they are on the new scale already.

```json
"national_ranking": { "mode": "elo_600",
  "importance": { "friendly": 10, "nations_league": [ 15, 25 ], "qualifiers": 25, "continental": [ 35, 40 ], "world_cup": [ 50, 60 ] } }
```

`importance` may be missing, whole or in part: the numbers above hold. Of two numbers, the second is from the quarter-finals on. `nations_league` holds for any competition of national teams that is none of the others.

**`national_team_dates`**: the days of the friendlies of the national teams, by confederation (`uefa`, `conmebol`, `concacaf`, `afc`, `caf`, `ofc`). The list of a confederation comes whole. `year` is the year of the World Cup's cycle, from 0 (the World Cup's) to 3; without it, the date holds every year. The days of the qualifiers do not change. The game arranges the friendlies 12 weeks before.

```json
"national_team_dates": { "uefa": [ { "date": "28/03", "weekday": "fri" }, { "date": "06/09", "weekday": "sat" }, { "date": "11/10", "weekday": "sat" } ] }
```

### 8.9 The individual awards (`awards`)

The list of the awards of the nation: the team of the week, the player of the month, the top goalscorer... It comes whole, in the place of the one the game has for the nation. A nation without it keeps the game's, and a new nation, which has none, gets the one of its file. The awards are the game's own: the news, the nation's awards screen, the history of each one, the reputation of who wins and the entry in the player's career.

```json
"awards": [
  { "award": "English Premier Division Team of the Week", "kind": "team_of_week", "competition": "eng_prm" },
  { "award": "English Players Player of the Year", "kind": "player_of_year", "competition": "eng_prm", "national": true, "day": "05/04", "reputation": [ 8000, 5000 ] },
  { "award": "English Players Young Player of the Year", "kind": "player_of_year", "competition": "eng_prm", "national": true, "age": 21, "day": "05/04", "reputation": [ 7000, 3500 ] },
  { "award": "English Premier Division Player of the Month", "kind": "player_of_month", "competition": "eng_prm", "months": [ 8, 5 ], "reputation": [ 5000, 1500 ] },
  { "award": { "db": "Belgian Golden Boot", "aliases": [ "Belgian Golden Shoe" ] }, "kind": "player_of_year", "matches": "calendar_year", "day": "30/12", "reputation": [ 5000, 2500 ] } ]
```

| Member | What it is |
|---|---|
| `award` | the name of the award in the database, with other names in `aliases`. One the database does not have stays out of the list, with a warning: the hub makes no awards in the database |
| `kind` | to whom and when: `team_of_week`, `team_of_year`, `player_of_year`, `manager_of_year`, `player_of_month`, `manager_of_month` |
| `competition` | the competition whose matches count. Only the player of the year and the one of the month may be without it: they are of the whole nation then. The manager's and the ones of the month are of a league; the others come from a cup too |
| `national` | `true`: the award is the nation's, on the screen and in the news, and only the matches are the competition's (the English player of the year comes from the top division) |
| `reputation` | what the award is worth, in the nation and in the world, from 0 to 10,000. The winner's reputation goes up by a part of it and is never below it; the second takes three quarters and the third half. Without it, 0 |
| `day` | the day an award of the year is given: after the last match that counts and until the day the season turns over (`season.end_day`), when the statistics start again |
| `months` | the first and the last month of an award of the month, from 1 to 12: `[8, 5]` goes from August to May |
| `by` | what makes the player of the year: `rating` (the average rating, the default), `goals`, `assists`, `man_of_match` (how many times he was the best on the pitch, only with `competition`) or `personality` (goals, assists, name and character, only with `matches`) |
| `position` | only the ones who play in it: `goalkeeper`, `defender`, `midfielder`, `attacker` |
| `age` | only who is up to this age |
| `players` | who may be the player of the year. Of the whole nation: `at_home`, the ones at its clubs (the default); `nationals`, the ones of the nation, wherever they play; `nationals_at_home`, the ones of the nation at its clubs; `nationals_or_at_home`, both; `foreigners`, the ones of other nations at its clubs. Of a competition: only `nationals` or `foreigners` |
| `matches` | of an award of the whole nation: the season's matches (`season`, the default) or the year's (`calendar_year`), for one given in December in the middle of a season |
| `formation` | how a team is laid out: `4-4-2` (the default), `4-3-3`, `5-3-2`, `4-4-2_diamond` |

- **The name of the season.** An award given after a season of two years is "2026/27"; one given in the middle of it, or of a season within one year, is "2026".
- **A member of another kind** does nothing, with a warning (`months` in an award of the year). What is missing (`day`, `months`, `competition`) or does not go together (`goals` with the calendar year) is an error.
- **The award of a competition that is turned off**, or of the extra division that was not loaded (`"extra_division": true`), stays out of the list.
- **The ones of the month** keep the winners of the season until the first month of the next one.
- The list is one for the whole career: it does not change by year (`variants`), and it holds only in a career that began with it.

## 9. Original values and fixes

The original file's value is always the 3.9.68's (decision 1), even when it is a defect; the fix comes as a preset (`"name": "fix_<what>"`) or a variant. So the hub with the original files gives the reference career.

**Safety rule:** an original file never changes the game, even with a mistake in it. Only what the player's file changes of the original goes in, and each change shows in `ddraw.log`. With no file of the player's, the hub writes nothing.

## 10. Validator

There is one, in Rust, for the editor and for the command line, the program `hub` (`central-base/`: `validate.rs`, with the members in `schema.rs` and the engine's ranges in `rules.rs`):

```
cd central-base && cargo run --release -- validate [--data <Data folder>] [--lang pt] [files, folders or ids]
```

With no files, it checks the original library, built into the program. With `--data`, it also checks against the database, which is only read: `club.dat`, `nat_club.dat`, `nation.dat`, `club_comp.dat`, `nation_comp.dat`, `staff_comp.dat`, `continent.dat` and the English names of `eng.lng`. The database's other names (`names`, §2) are those of the `world` file checked or, without one, of the `central` folder of that database's game; when the database lacks more than 20 of the names the game looks for, `validate` lists them at the end. Each finding gives the file, the place (`calendar.rounds.3.date`) and a sentence, in English or Portuguese. A file with only what it changes (§1) is checked over the original. The files hold in the order the game reads them (§1), and in the place of one it refuses the original's stays.

**Error** (the program exits with 1): the file is wrong in itself, with the others or with the database.

- A header that is not the hub's or is of another version; an `id` repeated or different from the file name; a single role (`top_league`, `main_cup`, `league_cup`, `super_cup`) declared twice in one nation.
- A new file, which the original library does not have, without the type (`class.type`), the name in the database (`identity.db`, or `new_competition.name`) or the place (`identity.nation`, or `identity.confederation`).
- A new competition with the name of another file's, in its first 50 letters: the game finds a competition by its name and would take the two for one.
- A value outside the member's form: its type, its range, an unknown word or mode, a date that does not exist, in a competition or in a nation (its season, windows, loans, limits and squad). For a value that is already the original's, only a warning (decision 1).
- A number the engine has no room for (§3.4), in the competition, in a variant or in a stage.
- `optional` changed in a competition of the original game, or the `needs` of one that the game's code plays (§11).
- A reference to a file that does not exist.
- A competition or nation the database lacks, under any of its names (only a warning for one of the original's that is turned off, or that is not to be held, `"entrants": []`); a club without a name, or that neither the ID nor the name finds, or that is of no country in the database; a club of another nation in a national competition, or of another continent in a continental one, without `"guest": true`.
- An entrant that does not say where the clubs come from, or that takes them from the competition itself without saying which ones of the last edition; a place the other competition does not have, below 1 or repeated.
- A transfer window without its first or its last day: the game takes all of the nation's or none.
- A variant that does not say when it holds, or that ends before it starts.
- Counts that do not close, in every season and for every number of clubs: too few rounds for the clubs and the legs; `opponents` (§3.2) that give no list of matches for those clubs; the size of the groups; the teams and ties of each knockout round; who goes from one stage to the next; a place the table or the group does not have (`table:25` in a league of 24, `g1:5` in a group of 4); a side of a group that does not exist or of a stage that does not come before; groups only for the screens (`display_only`) without a table that has them; `guests` that leave nobody at home; `cross` in a stage where somebody comes in after the first round.
- `ranking` (§3.3) in an order, a draw or a tie-break of a competition that has no list of points and names none that has it; one it names without a list.
- A table of the best thirds (`thirds`, §3.2) without a row for each set of groups, with a letter that is no group's, or with columns that no side takes.
- A draw that keeps clubs apart (`apart`, `halves`) where nothing is drawn, or `most` without `confederation`; `halves` in a table, or in a bracket that is drawn again; the `pots` of a knockout with other sizes, or beside `sides`; the greater class and the smaller one at home in one round; a best of three without one of the numbers it needs.
- A deciding match (`level`, §3.2) up to a tie-break the table does not have, or of other than two clubs, or with `rules.tiebreak_matches` 1, which is the original's; a campaign (`without`) that leaves out a stage not played before it; the bans of a stage (`bookings`, §8.4) that do not hold together with the rule of its ruling body.
- A stage of groups whose `count`, numbers in `stage` and list of sizes do not say the same number of groups: the game makes the ones of `stage`.
- Promotion and relegation: the clubs that go down from a division and the ones that come up from those below it, direct and by play-off (what each stage `decides`, §3.2), with the places the division gains or loses from one year to the next.
- Rounds the engine does not take, with the round and the reason: the list goes in whole or not at all.
- A competition that points to a ruling body of another nation.
- A league with matches after the day its nation's season turns (`season.end_day`).
- In `names` (§2), a name without the database's, or that is neither a text, a list of texts nor `null`.
- A row of a menu (§8.5) that does not say what it shows.
- In a pack, an item of `files` that is not a file of a competition, of a nation or of the `world`.
- `teams` (§3.3) in a competition that is not of a country; an age or a number out of range in `squad.age_rule` (§3.5).
- A ladder (§3.5) that is not of its first level; a level that does not say the same division of the clubs as the others (the national one or the state's); a cup with groups that does not say it is a division; with `same_year`, a league that starts before the one it waits for ends, and a pair of leagues that are not neighbours in the ladder or that makes the one at the top wait; the area (`areas`) of a division that is not in the ladder; the division `regroup` splits again and the ladder does not have, and the section only its first group says (the original's `regroup` holds while the player's file says no other; `[]` for none).
- Relegation by the average (§3.5) of more clubs than go down, by a table the league does not have, or with seasons without their points or their matches; a club in two pairs of second teams (§8.6).
- Warning: two cups with a mark (`mark`, §3.5) of the same confederation set up on the same day (`dates.setup`), for the order in which they choose their clubs is left unsaid.
- Error: a league that is its own "league below" (`rules.league_below`) or above, or two that name each other in a ring: the game would never get to the end of such a ladder at the turnover.

**Warning:** what the game leaves out of a right file, or what was probably not meant.

- A change the competition's code decides (§3.4), or with a value the engine does not read; a condition the game does not answer in it; a change of a stage it does not have; another number of rounds than the game plays; what the engine does not read of a nation (§8).
- A rule of a table, as the points and the tie-breaks, written in the `rules` of a cup: the sentence says in which stage it has to be.
- A tie-break the engine lacks (the cards, the lots), or past the fourth, in a competition the game's own code plays: it stays out, and the others hold, in their order. After the last one the game goes by the order of the grounds and clubs in the database.
- A member the format does not know; a code or bit without a known meaning. When a known name is close, the sentence gives it.
- A tie in which nobody goes through if the last match is drawn.
- A new competition nobody plays: one of a new nation that is not in the `competitions` of its file, and a new one between nations with no `entrants`. A league between nations is an error: the clubs of a league are the ones that have it as their division.
- Rounds to spare: dates nobody uses.
- A ranking of clubs (§3.3) nothing goes by; the clubs of it the database lacks.
- The head-to-head as a tie-break in a table where the clubs do not all meet (`opponents`); points of a win on penalties (`points_shootout`) in a table whose drawn matches do not go to them.
- A cut of `tie_matches` (§3.2) at places no table of the league gives.
- Home by the class in a knockout that gives no class to anybody; a bracket (`tree`) with a round that is drawn; a round drawn before the third match of the one above it.
- A side that is there more than once in one stage; a club that is twice in one list of entrants.
- An ID that is not the cited club's in the database (found by name); a name of more than one club in the database; a competition or nation that is only cited, or a club of a derby, of the tradition or of a preset, that the database lacks; the competition's nation or continent, when the database lacks it, because then where the clubs are from is not checked.
- A change of the structure without `"engine": "data"` (§3.4); and, with it, the other leagues of the ladder and the cups of the country that the hub plays too, a type it does not play, and what it does not read yet (§3.2, §3.5).
- In `names` (§2), a name neither the game nor a file looks for; the names this database does not have; one row given to two of the game's names, which would take the two for one.
- A new competition's name longer than the game keeps (the rest is cut), or with a character Windows takes in no file name (it becomes `_`).
- A league's `dates.end` after its nation's season turns; a stage of a league that starts before the one it waits for is over (`phase`).
- A table that splits into groups whose first group of the final places (`"decides": "places"`) does not have the 1st of the table: the game gives the title to the leader of that group.
- A club in the lists of two divisions: it plays only in the last one.
- A club the database does not have, in a competition of youth teams (§3.3): its team is made from what the file says, and the sentence cites them all, for one may be a name written wrong.
- A tie at the host of the group (`"home": "host"`, §3.2) without groups with `"value": "host"` in their rounds.
- `by_nation` (§3.3) with a member the cup does not have, or with sums that are not the game's.
- An entrant from an `optional` competition without a `fallback`; a pack that turns off what cannot be turned off (§11).
- A cup the hub plays with an entrant that says what only the original's code understands (§3.3): the hub passes over it, and the sentence says what becomes of the places left over (the best clubs of the country still out, or nobody). The editor, when it copies the rules of such a cup, proposes other entrants.
- A file of a pack that is left out, because a single one or a pack before it has the same `id`; files in the folders inside, which the game does not read.
- A preset with which the counts no longer close in one of the competitions it holds for. With too many presets for too many competitions, it says from which one on it did not check.

**The original library gives no error.** It has nine warnings, from 3.9.68 values: dates to spare (Greece, Ireland, Russia), the Japanese J2's `31/04`, and two cups that take clubs from one that can be turned off (the FA Cup from the FA Trophy, the Welsh Premier Cup from the Welsh Cup). With any of its presets the counts still close. Against the original database there are 4 more: three competitions the code looks for and the database lacks.

The same program writes the IDs into the files (`hub ids`), the dates of the ones without them (`hub dates`, §11.1), makes and opens packs (`hub export`, `hub import`, §11) and lists the files (`hub list`). With no arguments, it shows how to use each. It exits with 1 when `validate` finds errors, when `ids`, `export` or `import` leave clubs for the person to choose, or when the command could not be carried out.

**The game does the same when a career starts** (`rust/src/motor/central_gate.rs`): it checks the player's files against its database, leaves out the ones with an error (what the database asks for takes its place or, without that, the original's) and says it in one box, with everything in `ddraw.log`. A file whose only error is a club the database lacks, or one that is of no country there, stays: the career goes without that club.

### 10.1 The pack that fits a database

```
hub fit --data <Data folder> [--names <file>] [--out <pack>] [--lang pt]
```

It reads a database that gave the competitions other names, or has other numbers of clubs in the leagues, and writes one pack with only what the game needs to play it with the original's rules at its own sizes. What it did, and what it could not do, comes in plain words, a line for each. For a database of the original's names and numbers it writes nothing (`central-base/src/fit.rs`).

- **The names.** Every database of the game was made over the original's, and people, clubs and histories count the rows by number: a competition with another name is still on its row. The cups, the competitions between countries and the awards are found that way (`central-base/src/places.rs`): the row of the same place, when it is of the same nation (or continent) and of the same kind, and only in a database whose rows are where they were. The ladder of each nation's leagues is laid beside the database's divisions that have clubs, in the order of their reputation and then of the mean reputation of their clubs; the divisions of one reputation whose names begin with the same two words are parallel. The cups go by what their names say: a super cup, a league cup, the main one; in a database whose rows have moved, the competitions between nations go by the words of theirs and by the continent. What `--names` gives (a `world` file, a pack with one, or only the `names`, §2) comes first, and what the database has by the game's own name needs nothing. The player's files say the rows of their competitions too (`identity.db`): one of the original's that a file puts on another row has that one, when it has the clubs, and the row a new competition names is its alone. The original's that was in that place is not held (the Mercosur, in a database where its place is the Sudamericana's). Of two rows of one name the game finds only the first: the other is given to no competition and its clubs stay out, which is said. A competition that cannot be placed stays out, and is said.
- **The sizes.** When one league of a nation has another number of clubs, the ladder is played by the hub: `table.clubs`, a calendar made for those clubs on the days of the league's own season (or of the nation's, when they do not fit), and a round robin less when the days do not hold them all or they are more than 46 rounds. The promotions, the play-offs and the stages of the original stay when the validator takes them with the new number; otherwise the league is one plain table, or one for each part of the division, with as many clubs going up and down as in the original, or the nearest number the tables can share. A division of more than 46 clubs, which no season holds in one table, is played in tables of up to 24. The leagues of a nation go into the pack together: when the validator still refuses one, none goes, `hub fit` says why, and that nation is not to be chosen. A database whose French leagues have other numbers plays them with the promotions the original has from 2002 on, without the change of size of its first season.
- **The divisions merged, split or lost.** Parts of a division go to the league that has them all (`turnover.at_start`); one more parallel division than the original's is a new league, a copy of the last of them, which goes when a player's pack has the league it is a copy of, for then the pack says who plays the level; a level without clubs goes out of the ladder, which ends where the database's ends, and of the cups.
- **The cups** the hub plays with the leagues (§3.5) lose the sources that are gone and the clubs the database lacks. Of the ones only the game's code knows, the Copa do Brasil is played by the hub with the clubs of the national leagues, so is the FA Cup when the four English leagues do not have 92 clubs in all, and the Serie C Cup, Brazil's Champions Cup, the Football League Trophy and the MLS All-Star match are turned off when their leagues are not the original's. Brazil's state leagues with another number of clubs are played on their own days, one or two round robins as they fit; without the clubs, all of them are turned off. A cup in sections, which only the game's code plays (Sweden's), is one draw.
- **The places in the continental cups** stay the original's.
- **The reserve matches.** The computer keeps up to fourteen players back for the next match of the main side. On a fitted database the game takes that off before it picks the reserves, and grey players make up the side; the original does not, and lined up ten on the databases of today. It holds only in a career whose database asked for the fit.
- **What it cannot do:** the play-offs of a level with another number of parallel divisions are not made again.

A career of England and Italy saved in February and loaded goes on the same. On two other databases, careers of three months, with no file and with Austria, and of nine with the ready packs.

**The editor does the same when it opens a folder** (`refit`, in `central-editor/src/model/project.rs`): what the fit gives is what it shows, compares and takes back to in the place of the original. What it saves is still the difference from the library, with what the fit gave, because in the game a player's file takes the place of the fitted one. Only one that says nothing of what the fit changes (a file made for the original's database, which only changes the bench) goes over the fitted one, in the game and in the editor (`over_made`, in `central-base/src/pack.rs`): alone it would put a league of 18 clubs where the database has 20. One that says its own size holds whole, but for the ladder (`turnover`), which is of the database's divisions. When one of them does not close with the database's leagues it goes out, and the fitted one comes back. On the page "This database" the person corrects a link, which goes to the `names` of `world.json`; the names the game finds by itself are not saved.

## 11. Import, export, keep

- **Import:** a `competition`, a `nation` or a `pack`. So does its `menu.cfg`: it becomes the `menu` of the nation's file (§8.5), with the `id` of each competition taken from the `.txt` files beside it, from its row in the original's database or from the catalogue's sheets (`--sheets`), and the English texts of `ingles.tsv`.
- **Export:** any competition or nation, alone or in a pack. `hub export` does not make the pack when one of the files would be refused on import, and says which.
- **In the folder:** `central/` next to the exe, with the imported or edited files; what is not there comes from the originals built into the exe.
- **In the save:** `our_central.tmp`, a pack with the player's files as they came and the competitions turned off. A loaded career uses the save's, and changing the folder does not change a career in progress. A save without it (from the original game or an earlier version of ours) uses the folder.
- **The options a pack needs** (`options`): `"options": { "start_year": 2026, "manage_any_team": 1 }`. They are options of the game's NickPatcher and Rust Tweaks screens, by the key each has in `options.cfg`; the value is the text of the choice, or its number. They hold in the careers with the pack, whatever the player chose, which is kept and comes back without it; the screen says "by the pack" beside them. The player is told when the career begins, and so is an option this version of the game does not have. They go into the save. In a career in progress, a pack put into the folder turns nothing on.
- **Packs named by era**: "England Modern", "Italy Modern", "Brazil Modern"; the original database is "England 2001/02". The `pack` carries `label` and `era`, the files, the presets and the clubs (ID and name). Never an author's name: the hub is our own rewrite.
- **On import:** each club is resolved in the importer's database (§2); what is not found is listed for the person to choose the club. `hub import` writes one file for each competition and nation; what the pack turns off, the options it needs and its presets stay in `pack_<id>.json`, a pack without files. When one of the files is there already, it writes nothing; with `--replace`, it writes over them and removes the `pack_<id>.json` of an earlier version that the new one no longer uses.
- **Active or inactive**: an `optional` competition can be turned off by the player (whoever does not want the state leagues). The choice belongs to the career: it goes in the save, with the rules. An entrant that comes from a competition turned off uses the entrant's `fallback` (the next source); without one, the validator warns.
  - **Only an `optional` one goes off.** The original library has 54: Brazil's 12 state leagues and Champions Cup, the super cups, the league cups and other secondary cups, the Welsh Cup, the Confederations Cup, the Intercontinental Cup, Asia's Cup Winners Cup and Super Cup, the Interamerican Cup and the Merconorte. The pyramids' leagues, the other nations' main cups and the rest of the continental ones and the national teams' do not: the rest of the game stands on them. A request to turn one of these off is logged. In a competition of the original game the library says so: a player's file does not change `optional`. A new competition says its own.
  - **`needs`** says without which ones it is not held: Brazil's Champions Cup needs the 12 state leagues, and Asia's Super Cup the Cup Winners Cup, so turning one of them off turns it off too. The file of a competition of the original that the hub plays (`"engine": "data"`) says its own list. With other entrants (`entrants`) it needs only the ones it says; with the same ones, the library's list holds until it changes it: `"needs": []` in the Brazilian Super Cup keeps it in a career with the state leagues of 2001 off.
  - **The game goes on without it.** A competition that is off is not created. For the state leagues, the clubs that went to the Copa do Brasil by their place go by their reputation in the state; the league cup's European place goes back to the league position.

### 11.1 The catalogue (`central/catalogo`)

Every competition as it is, or was, really played: a file for each, in the folder of its country (or confederation) and era (`aut/2026/aut_premier.json`), written from the regulation of the edition. The folder has a `_pacote.json` with the name of the set (`label`, `era`, `about`, `inactive`), and `modelos.json` lists the formats, each with examples among those files: whoever wants the league phase of the Champions League in another cup starts from the file that has it.

The `about` block tells a person what the file is; the game does not read it:

| Member | What it says |
|---|---|
| `pt`, `en` | how it is played, in a few sentences |
| `model` | the format, by its `id` in `modelos.json` |
| `regulation` | the edition whose regulation it was written from |
| `prize_real` | what the competition pays in reality, in its own money; the amounts of the file are in proportion to those of 2001 |
| `not_as_real` | what is not as in the regulation, and why |
| `set` | in a player's file, the set of the catalogue it came from (`bra/2003`); the editor writes it when the file is used |
| `as_used` | in a player's file, a mark of the file as it came from the catalogue, which the editor writes with `set`: when the catalogue at hand has another version and the mark still fits the file, the editor offers to update it; a file changed by the person is left alone |

It shows what is in `indice.json`; a folder of a country and era that is not in it is read from its files, so that a new set shows as soon as it is put there. `regulation`, `prize_real`, each item of `not_as_real` and the `label` of the set may be one text, in Portuguese, or `{"pt": ..., "en": ...}`.

The dates come from `hub dates --year YEAR FOLDER`, by the `dates` and `generator` of each file (§4.1), the ones of a country together and clear of one another.

## 12. The safeguard

The hub checks the competitions it plays, puts right by itself what is wrong and goes on: the career never stops. **What is right is not touched:** with no file of the player's, on the original's database, the career is the same, draw by draw.

| When | What is checked and put right | Where |
|---|---|---|
| Before the career | the files and the database: a wrong file is left out, and one box says which (§10) | `central_gate.rs` |
| When the season, each stage and the turnover are made, and on loading | the places, the clubs that are twice, the calendar, who goes up and down (§3.6) | `central_mend.rs` |
| Every day, before the matches | the matches that do not happen, the two on one day, the stage or the season that does not end, the champion that is missing (§3.6) | `central_watch.rs` |
| Every day | what no repair covered goes to the log | `central_invariants.rs` |

When the repair is not enough the competition is held in the simple form, one table alone; when not even that fits it rests a year, its places are given by the last final table, and the next year it is tried again.

**The log.** Each repair is a line of `ddraw.log`: `central: <competition> in <year>: mended: ...`. What the day's check finds and no repair covers is `central invariant: ...`: an empty place, a club twice or in two divisions, clubs of the division out of the table, two champions or none, so many up and another number down, matches missing, two matches on one day. Those lines are for us: the player does not see them.

**The notice** (`central_copy.rs`, `tell`). The repairs made since the last time go into one box, "Competitions put right", when the manager is back at the screens after the days that ran; on holiday it waits for his return. It shows the first six and how many more there are, which are in the log. A test career (`CM_PARAR_EM`) has the log alone.

**The copy of the career before the turnover** (`central_copy.rs`, `before_turnover`). It is made without anybody asking, in every career, with files of the hub's or without:

- **What it is:** the game's own save, beside the career's, with its name and " - before the turnover" (in Portuguese, " - antes da virada"). A career never saved uses the words alone. It loads as any other. There is one: each turnover's takes the place of the last.
- **When:** at the end of the managers' turn in the afternoon of the day the country's season ends (`season.end_day`, §8.1), before the part of the day that turns the season over. It is where the game saves when the player asks, and the game goes by there on holiday too, and when Continue is pressed across the day. The country is the one of a human manager's club or national team; when none works in a country of the career, any of them.
- **The last good one is not lost:** the copy is made under another name (`.new`) and takes the place of the last only once it is whole. Without room on the disk (twice the last one, 100 MB at the least), with a folder that takes no file or with any error while saving, the game goes on without a box and the log says why (`central: no copy of the career before the turnover: ...`).
- **The career does not change:** the name of the save, the saved mark and the date of the last auto save stay as they were, the hall of fame is not written and no number is drawn.
- **A career that goes on from a copy** has the copy's name, and that file is now its save: the next copy has " 2" in its name, so as never to write over it. Whoever plays on from one should save it under another name: the next copy of the career it came from has the same name and takes its place.
- **What it costs:** a tenth of a second in the tests, up to a second and a half with the machine full, and 84 MB with England on the minimum database (96 MB with England and Italy). With the 27 countries: 1.8 seconds and 177 MB.
- **To turn it off:** the option "No copy of the career at season's end" (`no_turnover_copy`), in the group "The program" of the NickPatcher screen.
- **In the tests** it is made only with `CM_CENTRAL_COPIA=1`; `CM_CENTRAL_QUEBRA=disk:copy:N` pretends N MB free, and `notice:box:N` puts N lines in the notice.

**The day's check** looks at each competition of the hub's once a week, on the last two days of its country's season and on the day another season begins; at the matches of the day before, every day (but on 1 January, when last year's calendar is no longer in memory and asking for it would change the game's). With `CM_CENTRAL_CHECK=1` it looks at all of them every day, as in the tests. With 75 competitions of the hub's in the 27 countries that took 2 ms a time, less than 1% of the day; in normal use it is about a seventh (0.05 ms with the leagues of England and Italy). A career with no competition of the hub's spends nothing. With the same variable the log has, in lines of JSON, how each season ended before anybody changes division, who the next one is made of, by which line of its file each club came into a cup and every club that changed division;
