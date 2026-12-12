// What the core derives, re-done loosely for browser mode: standing. The real rules live in
// crates/core (progress.rs); this only has to feel right.

import { XP_PER_LEVEL, XP_PER_SIZE } from "../constants";
import type { Move, Standing } from "../types";
import { localDay } from "./data";

const WEEK = 7;

const dayBack = (back: number) => {
  const d = new Date();
  d.setDate(d.getDate() - back);
  return localDay(d);
};

/** XP, level and streak for one person, from every move on the field. */
export function standing(all: Move[], login: string): Standing {
  const doneDays: string[] = [];
  let xp = 0;
  for (const m of all) {
    if (m.state === "done" && m.doneBy === login) {
      xp += XP_PER_SIZE[m.size];
      if (m.doneAt) doneDays.push(localDay(new Date(m.doneAt)));
    } else if (m.state === "back" && m.by === login) {
      xp += Math.floor(XP_PER_SIZE[m.size] / 2);
    }
  }
  const on = (day: string) => doneDays.filter((d) => d === day).length;
  // Today counts once it has a move; until then the streak is whatever ended yesterday.
  let back = on(dayBack(0)) > 0 ? 0 : 1;
  let streak = 0;
  while (on(dayBack(back)) > 0) {
    streak++;
    back++;
  }
  return {
    login,
    xp,
    level: Math.floor(xp / XP_PER_LEVEL),
    intoLevel: xp % XP_PER_LEVEL,
    streak,
    doneToday: on(dayBack(0)),
    week: Array.from({ length: WEEK }, (_, i) => on(dayBack(WEEK - 1 - i))),
  };
}
