/** A replacement of `from..to` by `insert`. */
export interface Change {
  from: number;
  to: number;
  insert: string;
}

/** The one change that turns `now` into `next`, as short as it can be at both ends. */
export function changeBetween(now: string, next: string): Change {
  const most = Math.min(now.length, next.length);
  let from = 0;
  while (from < most && now[from] === next[from]) {
    from += 1;
  }
  let tail = 0;
  while (tail < most - from && now.at(-1 - tail) === next.at(-1 - tail)) {
    tail += 1;
  }
  return { from, to: now.length - tail, insert: next.slice(from, next.length - tail) };
}
