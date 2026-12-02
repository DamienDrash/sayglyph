// One shared frame scheduler for the overlay. Components register a job; a
// job returns false to leave. requestAnimationFrame runs only while a job is
// registered, so an idle overlay draws 0 frames. Per-frame values live in
// plain fields and go straight to the DOM, never into Svelte state.

type Job = (now: number) => boolean;

class Scheduler {
  readonly jobs = new Set<Job>();
  private raf = 0;
  /** Frames drawn so far (for checks: it must stand still when idle). */
  frames = 0;

  add(job: Job) {
    this.jobs.add(job);
    if (!this.raf) this.raf = requestAnimationFrame(this.tick);
  }

  remove(job: Job) {
    this.jobs.delete(job);
    if (!this.jobs.size && this.raf) {
      cancelAnimationFrame(this.raf);
      this.raf = 0;
    }
  }

  private tick = (now: number) => {
    this.raf = 0;
    this.frames++;
    for (const job of [...this.jobs]) if (!job(now)) this.jobs.delete(job);
    if (this.jobs.size) this.raf = requestAnimationFrame(this.tick);
  };
}

export const Anim = new Scheduler();

if (import.meta.env.DEV && typeof window !== "undefined") {
  (window as unknown as { __anim: Scheduler }).__anim = Anim;
}

export interface Run {
  dead: boolean;
}

/**
 * Calls `render(t, now)` every frame for `dur` ms (t from 0), then for as
 * long as `live()` holds. Set `dead` on the returned token to stop it.
 */
export function run(dur: number, render: (t: number, now: number) => void, live?: () => boolean): Run {
  const t0 = performance.now();
  const tok: Run = { dead: false };
  render(0, t0);
  Anim.add((now) => {
    if (tok.dead) return false;
    const t = Math.max(0, now - t0);
    render(t, now);
    return t < dur || (live ? live() : false);
  });
  return tok;
}
