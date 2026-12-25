// Writes to slow devices: one after the other, and only the newest value of each setting.
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/**
 * `first` is how long a value may still change before it is sent, `gap` the least time
 * between two writes. put(id, { run, done, failed }) replaces what waits under the same
 * id. `done(out, newest)` and `failed(error, newest)` hear whether a newer value already
 * waits, because then the answer is no longer what the user sees.
 */
export function latest({ first = 80, gap = 100 } = {}) {
  const waiting = new Map();
  let running = null;
  async function work() {
    await wait(first);
    while (waiting.size) {
      const start = Date.now();
      const [id, job] = waiting.entries().next().value;
      waiting.delete(id);
      const [tell, value] = await job.run().then((v) => [job.done, v], (e) => [job.failed, e]);
      tell?.(value, !waiting.has(id));
      if (waiting.size) await wait(Math.max(0, gap - (Date.now() - start)));
    }
    running = null;
  }
  return {
    put(id, job) {
      // To the end, so a slider that keeps moving never holds up the others.
      waiting.delete(id);
      waiting.set(id, job);
      running ??= work();
    },
    has: (id) => waiting.has(id),
    clear(prefix = "") { for (const id of waiting.keys()) if (id.startsWith(prefix)) waiting.delete(id); },
    /** Resolves when nothing is being sent and nothing waits. */
    async idle() { while (running) await running; },
  };
}
