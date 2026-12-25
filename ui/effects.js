// What the microphone page offers. The names and limits are the ones OBS uses.

/** Effect id, name, note, and its sliders: setting, name, min, max, step, unit, usual value. */
export const EFFECTS = [
  { id: "suppress", name: "Noise suppression", note: "RNNoise. Removes fans, hum and keyboard noise.", sliders: [] },
  { id: "gate", name: "Noise gate", note: "Silence while you do not speak.", sliders: [
    ["open_threshold", "Opens at", -80, 0, 1, "dB", -45], ["close_threshold", "Closes at", -80, 0, 1, "dB", -50],
    ["attack_time", "Attack", 1, 200, 1, "ms", 10], ["hold_time", "Hold", 0, 1000, 10, "ms", 250], ["release_time", "Release", 10, 1000, 10, "ms", 200]] },
  { id: "eq", name: "Equalizer", note: "Low is below 800 Hz, high is above 5 kHz.", sliders: [
    ["low", "Low", -20, 20, 0.5, "dB", 0], ["mid", "Middle", -20, 20, 0.5, "dB", 0], ["high", "High", -20, 20, 0.5, "dB", 0]] },
  { id: "compressor", name: "Compressor", note: "Brings quiet and loud words closer together.", sliders: [
    ["ratio", "Ratio", 1, 32, 0.5, ":1", 3], ["threshold", "Starts at", -60, 0, 1, "dB", -20],
    ["attack_time", "Attack", 1, 200, 1, "ms", 6], ["release_time", "Release", 1, 1000, 1, "ms", 80], ["output_gain", "Louder by", -12, 24, 0.5, "dB", 3]] },
  { id: "gain", name: "Gain", note: "Makes everything louder or quieter.", sliders: [["db", "Gain", -30, 30, 0.5, "dB", 0]] },
  { id: "limiter", name: "Limiter", note: "Stops sudden loud sounds from clipping.", sliders: [
    ["threshold", "Never above", -30, 0, 0.5, "dB", -3], ["release_time", "Release", 1, 1000, 1, "ms", 60]] },
];

/** An effect with its usual values, changed where `values` says so. */
export const usual = (id, values = {}) => ({ ...Object.fromEntries(EFFECTS.find((e) => e.id === id).sliders.map((s) => [s[0], s[6]])), ...values });

const set = (list) => Object.fromEntries(Object.entries(list).map(([id, values]) => [id, usual(id, values)]));

export const PRESETS = [
  { id: "off", name: "Off", effects: {} },
  { id: "clean", name: "Clean voice", effects: set({ suppress: {}, eq: { low: -2, high: 1.5 }, compressor: {}, limiter: {} }) },
  { id: "podcast", name: "Podcast", effects: set({ suppress: {}, gate: {}, eq: { low: 2, mid: -1, high: 2.5 }, compressor: { ratio: 4, threshold: -22, output_gain: 5 }, limiter: { threshold: -2 } }) },
  { id: "noisy", name: "Noisy room", effects: set({ suppress: {}, gate: { open_threshold: -38, close_threshold: -44 }, eq: { low: -6, mid: 1 }, compressor: { threshold: -18 }, limiter: { threshold: -4 } }) },
];

/** Which preset these effects are, if any. */
export const presetOf = (effects) => PRESETS.find((p) => {
  const [a, b] = [p.effects, effects];
  return Object.keys(a).length === Object.keys(b).length
    && Object.keys(a).every((id) => b[id] && Object.keys(a[id]).every((k) => Math.abs(a[id][k] - (b[id][k] ?? NaN)) < 1e-6));
})?.id;
