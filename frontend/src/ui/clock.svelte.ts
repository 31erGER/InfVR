// Uhr für Laufzeiten: ein Zeitgeber für alle, nur solange jemand hinsieht.
import { createSubscriber } from 'svelte/reactivity';

const subscribe = createSubscriber((update) => {
  const timer = setInterval(update, 5000);
  return () => clearInterval(timer);
});

export function now(): number {
  subscribe();
  return Date.now();
}
