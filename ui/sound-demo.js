// Sample data for the sound page when ui/index.html is opened in a normal browser.
import { filters, level } from "./sound-math.js";

const make = (name, note, ...bands) => ({ name, note, bands: bands.map(([kind, freq, gain, q]) => ({ on: true, kind, freq, gain, q })), preamp: 0, bass: 0, treble: 0 });
const speakers = "{0.0.0.00000000}.{11111111-2222-3333-4444-555555555555}";
// Add ?sound=missing, ?sound=ready or ?sound=other to the address to see the page without
// Equalizer APO, with it already at work, or on another system.
const look = new URLSearchParams(location.search).get("sound");
const state = {
  supported: look !== "other", folder: look === "missing" ? null : "C:\\Program Files\\EqualizerAPO\\config", active: look === "ready" ? "desktopus" : "peace", has_peace: true, has_more: false, can_undo: false,
  outputs: look === "other" ? [] : [
    { id: speakers, name: "Speakers (Example USB Audio)", default: true, attached: "yes", volume: 62, muted: false },
    { id: "{0.0.0.00000000}.{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}", name: "Headphones (Example Headset)", default: false, attached: "no", volume: 35, muted: false },
  ],
  settings: { outputs: { [speakers]: { on: true, preset: make("Desk", "", ["low_shelf", 90, 4, 0.7], ["peak", 240, -2, 1.1], ["peak", 3100, 2.5, 1.2], ["high_shelf", 9000, -1.5, 0.7]) } }, presets: [make("Desk", "", ["low_shelf", 90, 4, 0.7])], backup: null },
  ready_made: [make("Flat", "No change. The starting point for your own sound."),
    make("Warm", "Fuller low end and softer highs, for long listening.", ["low_shelf", 180, 2, 0.6], ["peak", 420, 1, 0.8], ["high_shelf", 6000, -2, 0.6]),
    make("Clear voice", "Brings speech forward, for calls, podcasts and lessons.", ["high_pass", 80, 0, 0.7], ["peak", 250, -2.5, 1], ["peak", 2800, 3, 1]),
    make("Bass lift", "More weight at the bottom without a boomy middle.", ["low_shelf", 90, 5, 0.7], ["peak", 230, -1.5, 1]),
    make("Movie", "Bigger effects, and dialogue that stays clear.", ["low_shelf", 70, 3.5, 0.7], ["peak", 350, -1.5, 0.9], ["peak", 2400, 2, 0.9], ["high_shelf", 9000, 1, 0.7]),
    make("Late night", "Less bass through the walls, voices still easy to follow.", ["low_shelf", 110, -6, 0.7], ["peak", 2500, 2.5, 0.8], ["high_shelf", 9000, -2, 0.7]),
    make("Footsteps", "Lifts small details in games and holds back rumble.", ["low_shelf", 100, -4, 0.7], ["peak", 260, -2, 1], ["peak", 3000, 4, 0.9], ["peak", 6000, 2, 1.4]),
    make("Small speakers", "For laptops and small desk speakers. Cuts bass they cannot play.", ["high_pass", 70, 0, 0.7], ["peak", 150, 3, 1], ["peak", 500, -1, 1], ["high_shelf", 9000, 2, 0.7])],
  peace_presets: ["Example preset"],
};
const own = state.settings;

export const calls = {
  sound_state: () => structuredClone(state),
  sound_save: ({ output, tuning }) => { own.outputs[output] = structuredClone(tuning); },
  sound_switch: ({ peace }) => { state.active = peace ? "peace" : "desktopus"; state.can_undo = true; },
  sound_undo: () => { state.active = "peace"; state.can_undo = false; return true; },
  sound_compare: ({ a, b }) => [a, b].map((p) => (p ? level(p) : -3)),
  sound_compare_end: () => {},
  sound_keep_preset: ({ preset }) => { own.presets = [...own.presets.filter((p) => p.name !== preset.name), structuredClone(preset)]; },
  sound_delete_preset: ({ name }) => { own.presets = own.presets.filter((p) => p.name !== name); },
  sound_import: ({ name }) => ({ preset: { ...make(name, "", ["peak", 800, 2, 1]), preamp: -2 }, skipped: ["GraphicEQ: 20 1; 30 2"] }),
  sound_import_peace: ({ name }) => ({ preset: make(name, "", ["peak", 800, 2, 1]), skipped: [] }),
  sound_export: ({ preset }) => ({ path: `${preset.name}.txt`, text: JSON.stringify(filters(preset)) }),
  sound_volume: ({ output, percent }) => { state.outputs.find((o) => o.id === output).volume = percent; },
  sound_mute: ({ output, muted }) => { state.outputs.find((o) => o.id === output).muted = muted; },
  sound_site: () => {},
};
