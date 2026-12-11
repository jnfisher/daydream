# Experience and gold

Make the whole game easier or harder by turning one dial: the experience monsters give, the
experience it takes to level, the coins monsters carry, or what items cost. Daydream shows
every value it will change before it changes anything, and one Undo takes it all back.

This is NMR's Multiply All Exp and Divide All Exp, for more than experience.

## 1. Open the tool

Go to **Workshop** on the left. **Experience and gold** is the first card under **Most used**.
(You can also press <kbd>Ctrl</kbd>+<kbd>K</kbd> and type `experience`.)

![The Workshop with the Experience and gold card outlined](images/xp-1-workshop.png)

## 2. Pick what to change

Each card is one dial:

| Dial | What it changes |
| --- | --- |
| Experience from monsters | Each monster's Experience |
| Experience from quests | Every `addexp` in quest, talk and room command scripts |
| Experience to level | What every level takes, for every class and race (their EXP %) |
| Coins monsters carry | The runic, platinum, gold, silver and copper monsters drop |
| Coins from quests | Every `givecoins` in the scripts |
| What items cost | Each item's Cost, which shops sell it for and buy it back at |

![The six dials, with Experience from monsters picked](images/xp-2-dials.png)

## 3. Choose how much

Pick a button (**×0.5** halves, **×2** doubles) or type any number in **Times**. The
**Preview** fills in straight away: how many records change, and each value before and
after. Nothing has changed yet.

![Times 1.5 picked; the preview shows giant rat going from 9 to 14 experience](images/xp-3-preview.png)

> [!TIP]
> To make leveling slower rather than kills worth less, use **Experience to level** with a
> number above 1.

## 4. Apply it

Scroll to the bottom of the preview and press **Apply**. A very large change asks you to
press and hold instead.

![Apply to 995 monsters, at the foot of the preview](images/xp-4-apply.png)

## 5. Check it, or take it back

The whole change is one entry in **Changes**, and the message at the bottom offers **Undo**.
Until you [publish](quick-start.md), you can take it back at any time.

![After applying: Changes counts 995 and the message offers Undo](images/xp-5-done.png)

## 6. Do the same for gold

Pick **Coins monsters carry** and apply the same way. Each dial is a separate step, so you
can undo one without the other.

![Coins monsters carry picked, with silver and copper going up by half](images/xp-6-coins.png)

## Going further

**Workshop › Scale a field** does the same for any number in any table, for a range of
records, with a cap. **Workshop › Drop rates** changes how often monsters drop items.
