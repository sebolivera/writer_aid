/** Runs a task once requests pause for `delay` ms, and at the latest `maxWait` ms after the first. */
export class Debouncer {
  private readonly task: () => void;
  private readonly delay: number;
  private readonly maxWait: number;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private firstAt = 0;

  /** Wraps `task`; nothing runs until {@link schedule} is called. */
  constructor(task: () => void, delay: number, maxWait = Number.POSITIVE_INFINITY) {
    this.task = task;
    this.delay = delay;
    this.maxWait = maxWait;
  }

  /** Asks for the task to run after the next pause. */
  schedule(): void {
    const now = Date.now();
    if (this.timer === undefined) {
      this.firstAt = now;
    } else {
      clearTimeout(this.timer);
    }
    const wait = Math.max(0, Math.min(this.delay, this.firstAt + this.maxWait - now));
    this.timer = setTimeout(() => this.flush(), wait);
  }

  /** Runs the task now if it was scheduled. */
  flush(): void {
    if (this.timer !== undefined) {
      this.cancel();
      this.task();
    }
  }

  /** Drops a scheduled run. */
  cancel(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  /** Whether a run is scheduled. */
  get pending(): boolean {
    return this.timer !== undefined;
  }
}
