// Claude's plain Markdown (session notes, the Coach's report) drawn as lines, without a
// Markdown library: headings, checkbox steps, bullets and text are all either shape uses.

const HEADING = /^#{1,3}\s+(.*)$/;
const STEP = /^\s*[-*]\s+\[( |x|X)\]\s+(.*)$/;
const BULLET = /^\s*[-*]\s+(.*)$/;

export type Line =
  | { kind: "heading"; text: string }
  | { kind: "step"; text: string; done: boolean }
  | { kind: "bullet"; text: string }
  | { kind: "text"; text: string };

/**
 * Splits Markdown into the lines to draw; blank lines are dropped.
 * @param source the Markdown text
 * @returns one entry per non-blank line, by kind
 */
export function parseLines(source: string): Line[] {
  return source.split("\n").flatMap((raw): Line[] => {
    const heading = HEADING.exec(raw);
    const step = STEP.exec(raw);
    const bullet = BULLET.exec(raw);
    if (heading) return [{ kind: "heading", text: heading[1] ?? "" }];
    if (step) return [{ kind: "step", text: step[2] ?? "", done: step[1] !== " " }];
    if (bullet) return [{ kind: "bullet", text: bullet[1] ?? "" }];
    return raw.trim() ? [{ kind: "text", text: raw.trim() }] : [];
  });
}
