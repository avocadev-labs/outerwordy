// What the window needs to know about moves. Pure: the core decides the rules (who may take a
// move); these only read what it sent.

import type { Move, MoveState, ProjectView } from "./types";

/** A block of the grouped move list, with the colour that carries its meaning. */
export interface MoveGroup {
  state: MoveState;
  color: string;
  moves: Move[];
}

const GROUP_ORDER: { state: MoveState; color: string }[] = [
  { state: "doing", color: "cyan" },
  { state: "todo", color: "violet" },
  { state: "back", color: "amber" },
  { state: "done", color: "green" },
];

/** True while someone other than `me` has the move in hand. */
export const takenByOther = (move: Move, me: string): boolean =>
  move.state !== "done" && !!move.by && move.by !== me;

/** The moves `me` could still do in a project, in list order. */
export const openMoves = (view: ProjectView, me: string): Move[] =>
  view.moves.filter((m) => m.state !== "done" && !takenByOther(m, me));

/** The move a project offers next: the one in hand, else the first open one. */
export function nextMove(view: ProjectView, me: string): Move | undefined {
  const open = openMoves(view, me);
  return open.find((m) => m.state === "doing") ?? open[0];
}

/** Splits moves into Doing, Up next, Come back to and Done, leaving out the empty groups. */
export const groupMoves = (moves: Move[]): MoveGroup[] =>
  GROUP_ORDER.map((g) => ({ ...g, moves: moves.filter((m) => m.state === g.state) })).filter(
    (g) => g.moves.length > 0,
  );
