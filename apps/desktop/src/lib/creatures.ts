// Fixed pixel creatures for screens that have no app of their own to draw.

import type { Cell } from "./types";

/** Turns rows of `#` (body) and `o` (eye) into Sigil cells, top row first. */
function cellsOf(rows: string[]): Cell[] {
  return rows.flatMap((row, y) =>
    [...row].flatMap((mark, x) => (mark === "." ? [] : [{ x, y, eye: mark === "o" }])),
  );
}

/** A session that belongs to no app: a small grey ghost. */
export const STRAY_CELLS = cellsOf([
  "..####..",
  ".######.",
  "########",
  "##o##o##",
  "########",
  "########",
  "##.##.##",
  "#..#...#",
]);

/** Claude's agents list on screen: three list lines. */
export const LIST_CELLS = cellsOf([
  "........",
  "########",
  "........",
  "######..",
  "........",
  "#######.",
  "........",
  "........",
]);
