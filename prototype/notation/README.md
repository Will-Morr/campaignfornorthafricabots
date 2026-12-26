# Move notation prototype

A text format for recorded games, modeled on chess PGN. One line per order,
readable by people, bots and language models, and replayable by the engine.

**Status: exploratory prototype.** It covers one exercise, the
[opposed Land practice cycle](../../bots/examples/land_cycle.rs) with one tank
per side. It changes no gate and no engine or bot code. The wider vocabulary
below is a proposal.

## A whole game

[games/withdraw.cna](games/withdraw.cna), with comments added in braces:

```
A plan Tk goal B1221 rally B1220 pace 3
C plan Tk goal B1222 rally B1125 pace 4

3.1 A first = wx 11                                   {game-turn 3, stage 1}
3.1 A Tk B1219-B1220-B1221 = cp 11 bp 8 fuel 58 dice 11
3.1 A done
3.1 C Tk B1225-B1224-B1223-B1222 = cp 9 bp 12 fuel 58 zoc dice 11
3.1 A react Tk B1221-B1220 = cp 9 bp 12 fuel 58 dice 11
3.1 C done
3.2 A first = wx 21
3.2 A Tk B1220-B1221 = cp 13 bp 4 fuel 56 dice 11
* stopped reaction
```

## The four parts

| Part | Form | Written by |
|---|---|---|
| **Header** | `[Name "value"]` tags for rules, starting position and dice | Host |
| **Plan** | `A plan Tk goal B1221 rally B1220 pace 3` | A side, privately |
| **Order** | `3.1 A Tk B1219-B1220` | A side |
| **Result** | Everything after ` = ` | Referee |

Orders are `first`, `second` (turn order), `Tk PATH` (move), `hold`, `again`
(another movement segment) and `done`. `react` marks a reply during the other
side's move. Results give CP left, breakdown points, fuel left in the supply
unit, `zoc` for enemy control, `broken`, or `rejected` with the reason. The last line starts with `*` and
says how the game ended.

**The engine stays the judge.** The parser knows the grammar, not the rules.
`check` resubmits each order and compares every result, so an edited record
fails. Revision numbers are left out because replay derives them. A stale or
out-of-turn submission therefore has no notation.

## Plans for high-level decisions

A plan is what a side wants. Orders are how it gets there. The practice bots
already work from a goal, a fallback hex and a pace, so `expand` turns two plan
lines into the full game above. A person or a language model can write plans and
leave the hex counting to a bot, or write each order directly.

## Hidden information

The host record holds everything. `seat A` and `seat C` write what one side may
see, built only from that seat's own engine views. They leave out dice, the
other side's plan and its orders. Enemy movement appears as sightings, such as
`3.1 A seen B1220 B1221`, without saying which counter moved.

## Audit proposed moves

`audit` judges orders before anyone plays them. Write the position as usual,
then the proposed orders without results. [games/proposed.cna](games/proposed.cna)
is an example, and part of its report reads:

```
 14  legal       3.1 A Tk B1219-B1220-B1221
 15  illegal     3.1 A Tk B1219-B1221                    rule 8.13: B1219 and B1221 do not touch
 16  unverified  3.1 A Tk B1219-B1218                    B1218 is outside the 21 hexes this exercise has terrain costs for
 22  illegal     3.1 C Tk B1225-B1224-B1223-B1222-B1322  rule 8.14: the tank must stop on entering enemy control at B1222
```

| Verdict | Meaning |
|---|---|
| **legal** | The rule checks pass and the engine accepts the order |
| **illegal** | The order breaks the printed rule named |
| **unverified** | Neither can be shown, usually because the engine lacks the rule, unit or terrain |

- **An engine rejection is not proof.** The engine refuses a move beyond a
  unit's CP, but rule 8.16 allows one at a cost, so that is unverified.
- **Plain lines run in sequence.** After one that is not legal, every later
  line is unverified because the position is unknown.
- **Lines starting with `?`** are separate alternatives at that point.
- **Dice.** The host audit plays each line with the dice in the file header, so
  a later verdict can depend on those rolls.

**Two reports.** `audit FILE` is for the host and uses everything. `audit A
FILE` judges only that side's `?` lines, using only what that side can see. It
says unverified where the answer would reveal something hidden.

The [tests](tests/audit.rs) try every order the notation can write, with routes
up to three hexes, at every point of six games. The rule checks and the engine
must never contradict each other, and a seat report must hold up against the
host's. This shows consistency with the engine. It is no independent review of
the rule readings.

## Run it

From this directory:

```sh
cargo run --locked --offline -- record withdraw        # or quiet, hold
cargo run --locked --offline -- check games/withdraw.cna
cargo run --locked --offline -- expand games/withdraw.cna
cargo run --locked --offline -- seat C games/withdraw.cna
cargo run --locked --offline -- audit games/proposed.cna
cargo run --locked --offline -- audit C games/proposed.cna
cargo test --locked --offline
```

## Proposed vocabulary for the rest of the game

None of this is parsed yet, so the audit reports it as unverified. Each row follows orders the engine or its
rehearsals already accept.

| Area | Proposed line | Existing engine order |
|---|---|---|
| Named units | `1.1 C RNF C3821-C3820` | [opening moves](../../engine/src/opening_move/reply/continuation.rs) |
| Declare fire | `3.1 A Tk forward` | [engagement](../../engine/src/engagement.rs) `Forward` |
| Choose targets | `3.1 A Tk plot TARGET` | `Plot`, sealed until both sides commit |
| Water issue | `1.2 A water CARRIER > II/3L 5` | [water issues](../../engine/src/opening_move/reply/continuation/handover/stage/water.rs) |
| Decline work | `1.1 A no convoy` | [handover](../../engine/src/opening_move/reply/continuation/handover.rs) `DeclineConvoy` |

Combat past the first contact, supply, air and convoys need engine work first.

## Prior art

- **[PGN](https://en.wikipedia.org/wiki/Portable_Game_Notation)** supplies the
  header tags, brace comments and closing result.
- **[Diplomacy orders](https://diplom.org/Email/judge/syntax.html)** supply the
  unit-then-path order line.
- **[Poker Hand History](https://arxiv.org/html/2312.11753v5)** records actor,
  action and private cards in one text file, with `??` for unknown cards.
- **[WARScribe](https://vindicta-platform.github.io/vindicta-foundation/concepts/warscribe-whitepaper/)**
  is a proposed notation for tabletop wargames, mostly Warhammer 40,000. Its
  pages do not discuss hidden information.
