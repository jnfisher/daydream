# Build a new area

This guide builds a small forest from the map: a first room set up just right, a trail and a
clearing copied from it, monster lairs in every other room, and an entrance. It works the
same on any map. The pictures use an empty map with one road room on it, so only the new
area shows.

## 1. Open the map and turn on Build

Open **World**, go to the map and select the room the new area will grow from. Press
**Build** (or <kbd>B</kbd>). In Build mode the arrow keys dig: a way into an empty cell makes
a new room there, joined to the room you are on.

![The World map with one road room and Build outlined](images/area-1-start.png)

## 2. Start with a blank room

Normally a new room is a copy of the room it is dug from, the way NMR's digger works. That's
handy inside an area, but the first room of a new area should not be a copy of the road (or
the town gate). Set **New rooms** to **are blank, to set up**.

![New rooms set to blank](images/area-2-blank.png)

## 3. Dig the first room and set it up

Press an arrow to dig the first room, then <kbd>Enter</kbd> to name it. Open its card and give
it everything the rest of the area should share: its description, its light, and any other
fields. This room is your **seed room**, the pattern for the area.

![The Dark Forest room's card, with its description and light](images/area-3-seed-room.png)

## 4. Make it the seed

With the seed room selected, set **New rooms** to **copy … (the room selected)**. From now on
every room you dig or stamp on this map is a copy of the seed room, wherever you dig it from.

![New rooms set to copy Dark Forest](images/area-4-pin.png)

## 5. Dig the trail

Type a number before an arrow to dig a line: <kbd>4</kbd> then <kbd>→</kbd> digs four rooms.
You can also drag out from a room, or Shift and click a cell to dig straight to it. Each new
room is a copy of the seed.

![Four new forest rooms dug in a line](images/area-5-line.png)

> [!TIP]
> Every dig shows up at once and can be taken back with its message's **Undo**, or
> <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

## 6. Stamp a clearing

**Stamps** are ready-made shapes: a crossroads, a room with a loop, a patch of woods. Open
**Stamps**, pick one and move it over the map. The preview shows where it will land and how it
joins up; click to put it down. Stamped rooms are copies of the seed room too.

![The Forest patch stamp previewed below the trail](images/area-6-stamp.png)

## 7. Pick the rooms for lairs

A **lair** is a room where monsters live and come back after they're killed. Lairs work best
with a quiet room between them, so players can rest. Turn Build off and press
<kbd>Ctrl</kbd>+<kbd>A</kbd> to pick every room on the map, then Alt and click any room you want
to leave out (here, the road). Press **Every other room**.

![The whole forest picked, with Every other room outlined](images/area-7-picked.png)

Daydream keeps the rooms one step, three steps, five steps and so on from where players come
in, and never two rooms joined to each other, so no two lairs sit side by side.

![Half the rooms are left picked](images/area-8-every-other.png)

## 8. Make them lairs

In the bar at the top, **Set on N rooms › Monsters** chooses which monsters live there: a
monster **group** and a range of **indexes** inside it, and how many can be there at once.
Then **Set on N rooms › Room type** sets them to **Lair**. Which monsters a group and index
range bring is explained in [Groups and indexes](groups-and-indexes.md).

![The picked rooms with Monsters and Room type set](images/area-9-lairs.png)

## 9. Name the entrance

Give the first room a name that marks the way in. Select it, press <kbd>Enter</kbd> in Build
mode (or change **Name** on its card), and type the new name.

![The first room renamed Edge of the Dark Forest](images/area-10-entrance.png)

To let players in, give a room they can already reach an exit to the entrance.

## 10. Walk it

Press **Walk** (or <kbd>P</kbd>) and use the arrow keys to walk the area as a player would, to
check that every exit goes where you meant. <kbd>Esc</kbd> goes back to editing.

![Walking from the entrance into the forest](images/area-11-walk.png)

When it's right, [publish](quick-start.md) to put the area in your game.
