// One device in one file, to hand to somebody else: what Desktopus knows about it and its 3D model.
// Data only, like the files it is made of. No settings, no serial number.
import { load } from "./view3d/model.js";

export const MOST = 1_500_000;

/** The model files a model is made of, the wanted one first. */
export async function chain(id, read, kind) {
  const files = [];
  await load(id, async (next) => { const f = await read(next); files.push(f); return f; }, kind);
  return files;
}

/** `definition` and `models` as they are on disk. One of them may be missing. */
export function pack({ name, kind }, definition, models = []) {
  if (!definition && !models.length) throw new Error("Desktopus has nothing of its own to share about this device yet. Save its device report instead.");
  return JSON.stringify({ desktopus: 1, name, kind, ...(definition && { definition }), ...(models.length && { models }) }, null, 1);
}

/** What a file holds, whichever kind it is: a shared device, a device file, a VIA file or a 3D model. */
export function unpack(text) {
  if (text.length > MOST) throw new Error("The file is too large.");
  let file;
  try { file = JSON.parse(text.replace(/^\uFEFF/, "")); } catch { throw new Error("This is not a Desktopus file."); }
  if (!file || typeof file !== "object" || Array.isArray(file)) throw new Error("This is not a Desktopus file.");
  if ("desktopus" in file) {
    if (file.desktopus !== 1) throw new Error("This file was made by a newer Desktopus. Update the app to open it.");
    const { name, kind, definition = null, models = [] } = file;
    if (typeof name !== "string" || !name || name.length > 100 || typeof kind !== "string" || !Array.isArray(models) || models.length > 5 || (!definition && !models.length)) throw new Error("This file is not complete.");
    return { name, kind, definition, models };
  }
  if ("schema" in file || "matrix" in file) return { name: file.name, kind: file.kind ?? "keyboard", definition: file, models: [] };
  // A model on its own: the user says in the settings which device wears it.
  return { name: null, kind: file.kind, definition: null, models: [file] };
}

/** Under which name a shared model waits for its device. */
export const nameKey = ({ kind, name }) => `${kind}:${name.toLowerCase()}`;
export const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
