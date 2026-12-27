/**
 * Sends values one call at a time, so they arrive in order. Whatever builds up
 * during a call is merged into the next one.
 */
export function createQueue<T>(send: (value: T) => Promise<unknown>, merge: (waiting: T, next: T) => T) {
  let waiting: { value: T } | null = null;
  let ready = false;
  let busy = false;

  async function run() {
    if (busy || !ready) return;
    busy = true;
    while (waiting) {
      const { value } = waiting;
      waiting = null;
      // A failure belongs to a session that has ended. The next value may still matter.
      await send(value).catch(() => {});
    }
    busy = false;
  }

  return {
    push(value: T) {
      waiting = { value: waiting ? merge(waiting.value, value) : value };
      void run();
    },
    /** Holds values back until there is somewhere to send them. */
    setReady(now: boolean) {
      ready = now;
      void run();
    },
    clear() {
      waiting = null;
    },
  };
}
