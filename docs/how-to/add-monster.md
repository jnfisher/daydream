# Add a monster

The quickest way to a new monster is to copy one that is close to what you want. This guide
makes a "shadow wolf" from the dire wolf and has it turn up in the Darkwood Forest. Read
[Groups and indexes](groups-and-indexes.md) first if you haven't: it explains how rooms decide
which monsters appear.

## 1. Open the monster to start from

Find the monster with <kbd>Ctrl</kbd>+<kbd>K</kbd> (or **Library › Monsters**) and open it. Press
**Copy**, then **Copy** again: Daydream offers the next free monster number.

![The dire wolf's card with Copy outlined](images/monster-1-start-from.png)

## 2. Make it your own

Change its **Name**, then its numbers. The dots under each number show where it sits among the
other monsters of its group, so you can see straight away whether it's too tough.

![The copy renamed shadow wolf, with new Hitpoints and Experience](images/monster-2-change.png)

> [!TIP]
> **Fight it** at the top tries the monster against a character in the Combat lab.

## 3. Check its group and index

Under **Who it is**, **Group** and **Index** decide where it spawns. A copy keeps the original's,
so the shadow wolf is in Group 5 at index 13, right on top of the dire wolf.

![Group 5 and Index 13 outlined](images/monster-3-group.png)

## 4. Give it a free index

Further down, **Where it spawns** lists the group's **free indexes** and warns that index 13 is
shared: rooms that pick it would spawn either wolf, half as often each. Press **Use 4** to move
the shadow wolf to the first free index, then **Save**.

![Free indexes, with Use 4 and the shared-index warning](images/monster-4-shared.png)

Pick a free index *inside* a range the group's rooms already take, and the monster joins those
rooms straight away. Pick one outside every range (here, 101 and up), and no room spawns it
until you give some rooms that index.

## 5. See where it will appear

**Where it spawns** now counts the rooms that will spawn it, by name, and shows it on the
group's ladder between its neighbours.

![119 rooms spawn it, mostly Darkwood Forest; the shadow wolf at index 4 on the ladder](images/monster-5-where.png)

## 6. Check from a room

Open one of those rooms (or any room) and look at **What spawns here**. It lists every monster
the room can spawn and how likely each is, as the game picks them.

![A Darkwood Forest lair's What spawns here, with the shadow wolf at 28%](images/monster-6-room.png)

To give the monster rooms of its own instead, see [Build a new area](build-area.md): set the
rooms' **Monsters** to its group and an index range that covers it. When it's right,
[publish](quick-start.md).

