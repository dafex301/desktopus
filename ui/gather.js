// Which devices get a card. Without the page, so that it can be tested.
const plain = (s) => s.normalize("NFKD").toLowerCase().replace(/ø/g, "o").replace(/[^a-z0-9]/g, "");
/** Whether two names mean one product, as with a microphone that is also listed as a plain USB device. */
export const same = (a, b) => plain(a).length > 4 && plain(b).includes(plain(a));
/** A camera and an audio box bring a microphone along, with nearly the same name. */
const product = (s) => plain(s.replace(/\b(stream ?camera|camera|webcam|audio|microphone)\b/gi, ""));
const ORDER = ["keyboard", "mouse", "controller", "headset", "mic", "webcam", "interface", "speaker", "monitor", "pad", "tablet", "other"];

/**
 * Adds what was here before and is not now, and leaves out what is listed twice.
 * `lists` holds one array for each source, or null for one that failed just now.
 */
export function gather(lists, known, before = []) {
  const now = lists.flatMap((l, source) => l?.map((d) => ({ ...d, source })) ?? before.filter((d) => d.source === source));
  const media = now.filter((d) => d.kind === "webcam" || d.kind === "mic");
  const all = now.filter((d) => !(d.kind === "other" && d.quiet && media.some((m) => same(d.name, m.name))));
  // One card for one product: such a microphone waits under "Add device" while there is a real one.
  const mics = all.filter((d) => d.kind === "mic" && !d.quiet);
  const extra = mics.filter((m) => product(m.name).length > 4 && all.some((d) => ["webcam", "speaker", "interface", "headset"].includes(d.kind) && !d.quiet && [d.name, d.also ?? d.name].some((n) => product(n) === product(m.name))));
  if (extra.length < mics.length) for (const m of extra) m.quiet = true;
  // The same product can have another id, for example on its cable and on its receiver.
  const here = (k) => all.some((d) => d.id === k.id || (d.name === k.name && d.maker === k.maker && d.kind === k.kind));
  for (const k of Object.values(known)) if (!here(k)) all.push({ ...k, battery: null, connected: false });
  return all.sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind));
}
