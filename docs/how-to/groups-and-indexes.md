# Groups and indexes

This page explains how MajorMUD decides which monsters appear in a room. You need it when you
add a monster or give rooms monsters, and nowhere else.

## The short version

- Every monster has a **Group** and an **Index**.
- Every room that spawns monsters has a **group** (its Monster Type) and an **index range**
  (Min Index to Max Index).
- A room can spawn any monster of its group whose index is inside its range.

So a group is a family of monsters that belong together (the Darkwood Forest's dogs, spiders and
goblins), and the index is each monster's place in the family, usually weakest first. A room
says "this family, from here to here".

| Room | Can spawn |
| --- | --- |
| Group 5, index 1 to 5 | dark goblin archer (1), bandit (2), wild dog (3), forest spider (5) |
| Group 5, index 10 to 15 | dark goblin (10), kobold slave (11), black orc (12), dire wolf (13), … |

Two monsters on the same index share it: rooms that take that index spawn either one. That's
sometimes what you want, but usually a new monster should get an index of its own.

## Names you may know from Nightmare Redux

Daydream shows a group as **Group 5 · 10**. The first number is the name NMR uses ("Group 5"),
and the second is the number stored in the game's files (the room's "Mon Type"). Groups 1 to 30
are stored as 6 to 35, because 0 to 5 are the special kinds (Lair, Wanderer, NPC, Living,
Random, Guard). Daydream always shows both, so you never have to add five.

## Finding free indexes

**Workshop › Monster groups** (NMR's Create Monster/Index List) lists every group and index
with its monsters, and each group's **free indexes**: the ones no monster uses yet. Type a
group's stored number and a slash, like `10/`, to see one group.

![The Monster groups list for Group 5, with its free indexes outlined](images/groups-1-list.png)

A monster's card shows the same thing for its own group under **Where it spawns**: the rooms
that spawn it, the group's monsters in index order (the green bar over an index means rooms
take it), and its free indexes.

![The dire wolf's Where it spawns, with the Group 5 ladder](images/groups-2-ladder.png)

## When you need to think about it

- **Adding a monster:** give it a free index inside a range rooms already take, or a new one
  and then rooms that take it. See [Add a monster](add-monster.md).
- **Building an area:** pick the group and the index range for its rooms, with **Set on N rooms ›
  Monsters** on the map. See [Build a new area](build-area.md).
- **Moving a group:** Monster groups' **Move a group or index** moves monsters and the rooms
  that spawn them together, so nothing is left spawning nothing.
