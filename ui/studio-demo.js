// Sample cameras, microphones and OBS for demo.js.
const c = (id, name, min, max, step, value, auto) => ({ id, name, min, max, step, default: value, value, auto: !!auto, can_auto: auto !== undefined, can_manual: true });
const first = [c("exposure", "Exposure", -13, -2, 1, -5, true), c("gain", "Gain", 1, 64, 1, 64), c("backlight", "Backlight compensation", 0, 18, 1, 9), c("white_balance", "White balance", 2000, 10000, 100, 5000, true),
  c("brightness", "Brightness", 0, 100, 1, 50), c("contrast", "Contrast", 0, 100, 1, 50), c("saturation", "Saturation", 0, 100, 1, 50), c("sharpness", "Sharpness", 0, 100, 1, 50), c("focus", "Focus", 0, 100, 1, 0, true), c("zoom", "Zoom", 0, 100, 1, 0)];
const camera = { controls: structuredClone(first), saved: false };
let microphone = { percent: 78, muted: false, saved: false };
let obs = null;
const filters = {};
const need = () => { if (!obs) throw "Connect to OBS first"; return obs; };

export const studioCalls = {
  studio_devices: () => [
    { key: "camera:demo", name: "Demo Camera", kind: "camera", hardware: true },
    { key: "microphone:demo", name: "Desktop Microphone (Demo USB Mini)", kind: "microphone", hardware: true },
    { key: "camera:virtual", name: "OBS Virtual Camera", kind: "camera", hardware: true },
    { key: "microphone:any", name: "Microphone without settings", kind: "microphone", hardware: false }],
  camera_read: () => structuredClone(camera),
  camera_set: ({ id, value, auto }) => { camera.saved = true; Object.assign(camera.controls.find((x) => x.id === id), { value, auto }); return structuredClone(camera); },
  camera_restore: () => { camera.controls = structuredClone(first); return structuredClone(camera); },
  microphone_read: () => microphone,
  microphone_set: ({ percent, muted }) => (microphone = { percent, muted, saved: true }),
  microphone_restore: () => (microphone = { percent: 78, muted: false, saved: true }),
  microphone_peak: () => 0.02 + Math.random() * 0.2,
  /** The password "no" is refused, anything else works. */
  obs_connect: ({ password }) => { if (password === "no") throw "OBS did not accept the password"; return (obs = { version: "31.0.0 (sample)", cameras: ["Webcam", "Capture card"], microphones: [], virtual_camera: false }); },
  obs_status: () => obs, obs_disconnect: () => { obs = null; }, allow_media: () => {},
  obs_read: ({ source }) => need() && (filters[source] ?? { effects: {}, lut: null, others: 1 }),
  obs_apply: ({ source, effects, lut }) => need() && (filters[source] = { effects, lut: lut && `${lut.name}.demo.cube`, others: 1 }),
  obs_create_source: ({ group }) => { need()[group === "camera" ? "cameras" : "microphones"].push(group === "camera" ? "Desktopus Camera" : "Desktopus Microphone"); return { ...obs }; },
  obs_virtual_camera: ({ on }) => (obs = { ...need(), virtual_camera: on }),
};
