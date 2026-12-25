// The live picture and sound. Nothing starts without a click, nothing is stored,
// and stop() turns the device off.
import { correction, grade, linearColors } from "./looks.js";

/** Opens the device with this name. `wanted` tells whether the user still waits for it. */
async function open(kind, name, invoke, wanted) {
  if (!navigator.mediaDevices?.getUserMedia) throw new Error("This system's web view does not offer cameras or microphones");
  // The system must not change the sound, or the input level, on its own.
  const base = kind === "camera" ? { width: { ideal: 1280 }, height: { ideal: 720 } } : { echoCancellation: false, noiseSuppression: false, autoGainControl: false };
  const start = async (id) => {
    await invoke("allow_media", { group: kind });
    const settings = id ? { ...base, deviceId: { exact: id } } : base;
    const stream = await navigator.mediaDevices.getUserMedia(kind === "camera" ? { video: settings } : { audio: settings });
    if (wanted()) return stream;
    stop(stream);
    return null;
  };
  // Names look like "Webcam (3564:fefb)". They are hidden until the first permission.
  const find = async () => {
    const list = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === (kind === "camera" ? "videoinput" : "audioinput") && d.label);
    const hit = list.find((d) => d.label.startsWith(name));
    if (list.length && !hit && name) throw new Error(`The web view does not list ${name}`);
    return hit?.deviceId;
  };
  try {
    const id = await find();
    const stream = await start(id);
    if (!stream || id || !name || stream.getTracks()[0].label.startsWith(name)) return stream;
    // The very first time the web view picks one by itself. Swap a wrong one.
    stop(stream);
    return await start(await find());
  } catch (e) {
    if (e.name === "NotAllowedError") throw new Error(`Access to the ${kind} was refused. Check your system's privacy settings.`);
    if (e.name === "NotReadableError" || e.name === "AbortError") throw new Error(`The ${kind} is busy. Close it in other programs, such as OBS, and try again.`);
    if (e.name === "NotFoundError") throw new Error(`No ${kind} was found`);
    throw e;
  }
}

const stop = (stream) => stream?.getTracks().forEach((t) => t.stop());

const VERTEX = `#version 300 es
out vec2 at;
void main() { vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1); at = vec2(p.x, 1. - p.y); gl_Position = vec4(p * 2. - 1., 0, 1); }`;
// The same steps as grade() in looks.js, with sharpening after them.
const FRAGMENT = `#version 300 es
precision highp float; precision highp sampler3D;
in vec2 at; out vec4 result;
uniform sampler2D frame; uniform sampler3D lut;
uniform mat3 matrix; uniform vec3 offset; uniform float power, amount, size, sharp; uniform bool plain;
vec3 light(vec3 c) { return mix(c / 12.92, pow((c + .055) / 1.055, vec3(2.4)), step(.04045, c)); }
vec3 srgb(vec3 c) { return mix(c * 12.92, 1.055 * pow(c, vec3(1. / 2.4)) - .055, step(.0031308, c)); }
vec3 grade(vec2 p) {
  vec3 c = clamp(matrix * pow(light(texture(frame, p).rgb), vec3(power)) + offset, 0., 1.);
  if (amount > 0.) c = mix(c, texture(lut, (srgb(c) * (size - 1.) + .5) / size).rgb, amount);
  return clamp(srgb(c), 0., 1.);
}
void main() {
  if (plain) { result = vec4(texture(frame, at).rgb, 1); return; }
  vec3 c = grade(at);
  if (sharp > 0.) {
    vec2 d = 1. / vec2(textureSize(frame, 0)); vec3 around = vec3(0);
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) if (x != 0 || y != 0) around += grade(at + vec2(x, y) * d);
    c = clamp(c + sharp * (8. * c - around), 0., 1.);
  }
  result = vec4(c, 1);
}`;

/** Stands in for the camera until it is started: sky, land, skin tones and greys. */
function testPicture() {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [640, 360];
  const g = canvas.getContext("2d");
  const fill = (from, to, y, h) => {
    const paint = g.createLinearGradient(0, y, 0, y + h);
    paint.addColorStop(0, from);
    paint.addColorStop(1, to);
    g.fillStyle = paint;
    g.fillRect(0, y, 640, h);
  };
  fill("#5b8fc9", "#d9e4ea", 0, 200);
  fill("#6f8f4e", "#2f3d25", 200, 160);
  ["#f3d3bd", "#d9a27e", "#a86f4b", "#5c3a28"].forEach((skin, i) => {
    const x = 110 + i * 140;
    g.fillStyle = ["#b23a3a", "#2f5d8c", "#d8a13a", "#4a7a5a"][i];
    g.beginPath(); g.ellipse(x, 330, 62, 90, 0, 0, 7); g.fill();
    g.fillStyle = skin;
    g.beginPath(); g.ellipse(x, 190, 38, 48, 0, 0, 7); g.fill();
  });
  for (let i = 0; i < 16; i++) { g.fillStyle = `rgb(${i * 17},${i * 17},${i * 17})`; g.fillRect(i * 40, 338, 40, 22); }
  return canvas;
}

export class Preview {
  constructor(canvas, invoke) {
    Object.assign(this, { canvas, invoke, look: { color: {}, lut: null, amount: 1, sharpness: 0 }, before: false, turn: 0, stream: null, still: testPicture() });
    this.video = Object.assign(document.createElement("video"), { muted: true, playsInline: true });
    this.gl = canvas.getContext("webgl2");
    if (!this.gl || !this.prepare()) {
      // A canvas that once gave out WebGL cannot switch, so use a new one.
      const plain = canvas.cloneNode();
      canvas.replaceWith(plain);
      this.gl = null;
      this.canvas = plain;
      this.flat = plain.getContext("2d", { willReadFrequently: true });
    }
    this.draw();
  }

  prepare() {
    const gl = this.gl;
    const program = gl.createProgram();
    for (const [type, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.warn("Preview without WebGL:", gl.getProgramInfoLog(program));
      return false;
    }
    gl.useProgram(program);
    this.at = (name) => gl.getUniformLocation(program, name);
    gl.uniform1i(this.at("frame"), 0);
    gl.uniform1i(this.at("lut"), 1);
    const texture = (unit, target) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(target, gl.createTexture());
      for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T, gl.TEXTURE_WRAP_R]) gl.texParameteri(target, side, gl.CLAMP_TO_EDGE);
      for (const filter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(target, filter, gl.LINEAR);
    };
    texture(1, gl.TEXTURE_3D);
    texture(0, gl.TEXTURE_2D);
    return true;
  }

  show(look, before = this.before) {
    this.look = look;
    this.before = before;
    if (!this.stream) this.draw();
  }

  async start(name) {
    this.stop();
    const mine = this.turn;
    const stream = await open("camera", name, this.invoke, () => mine === this.turn);
    if (!stream) return false;
    this.stream = stream;
    // Pulling the plug ends the track.
    stream.getTracks()[0].onended = () => { this.stop(); this.onend?.(); };
    this.video.srcObject = stream;
    // Not awaited: it only settles once the first picture is there.
    this.video.play().catch(() => {});
    const next = () => {
      if (mine !== this.turn) return;
      this.draw();
      requestAnimationFrame(next);
    };
    next();
    return true;
  }

  stop() {
    this.turn++;
    stop(this.stream);
    this.stream = this.video.srcObject = null;
    this.draw();
  }

  draw() {
    const live = this.stream && this.video.videoWidth;
    if (this.stream && !live) return;
    const source = live ? this.video : this.still;
    const [w, h] = live ? [source.videoWidth, source.videoHeight] : [source.width, source.height];
    const { canvas, gl, look, before } = this;
    if (!gl) return this.drawPlain(source, w, h);
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    gl.viewport(0, 0, w, h);
    gl.activeTexture(gl.TEXTURE0);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
    if (look.lut && this.loaded !== look.lut) {
      const { size } = look.lut;
      const light = linearColors(look.lut);
      const four = new Float32Array(size ** 3 * 4).fill(1);
      for (let i = 0; i < size ** 3; i++) four.set(light.subarray(i * 3, i * 3 + 3), i * 4);
      gl.activeTexture(gl.TEXTURE1);
      gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGBA16F, size, size, size, 0, gl.RGBA, gl.FLOAT, four);
      this.loaded = look.lut;
    }
    const { power, matrix, offset } = correction(look.color);
    gl.uniform1i(this.at("plain"), before ? 1 : 0);
    gl.uniform1f(this.at("power"), power);
    // The matrix has rows, WebGL wants columns.
    gl.uniformMatrix3fv(this.at("matrix"), true, matrix.flat());
    gl.uniform3fv(this.at("offset"), offset);
    gl.uniform1f(this.at("amount"), look.lut ? look.amount : 0);
    gl.uniform1f(this.at("size"), look.lut?.size ?? 2);
    gl.uniform1f(this.at("sharp"), look.sharpness);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  /** Slow, so small and without sharpening. */
  drawPlain(source, w, h) {
    const { canvas, flat, look, before } = this;
    const [width, height] = [240, Math.round((240 * h) / w)];
    if (canvas.width !== width || canvas.height !== height) [canvas.width, canvas.height] = [width, height];
    flat.drawImage(source, 0, 0, width, height);
    if (before) return;
    const image = flat.getImageData(0, 0, width, height);
    const p = image.data;
    for (let i = 0; i < p.length; i += 4) {
      const c = grade([p[i] / 255, p[i + 1] / 255, p[i + 2] / 255], look);
      for (let k = 0; k < 3; k++) p[i + k] = c[k] * 255;
    }
    flat.putImageData(image, 0, 0);
  }

  /** Turns the camera off and gives the graphics memory back. */
  close() {
    this.stop();
    this.gl?.getExtension("WEBGL_lose_context")?.loseContext();
  }
}

/** The microphone's level, and its sound in the speakers if the user asks for it. */
export class Sound {
  constructor(invoke) {
    Object.assign(this, { invoke, turn: 0, stream: null, context: null });
  }

  async start(name) {
    this.stop();
    const mine = this.turn;
    const stream = await open("microphone", name, this.invoke, () => mine === this.turn);
    if (!stream) return false;
    this.stream = stream;
    stream.getTracks()[0].onended = () => { this.stop(); this.onend?.(); };
    this.context = new AudioContext({ latencyHint: "interactive" });
    this.meter = new AnalyserNode(this.context, { fftSize: 2048 });
    this.context.createMediaStreamSource(stream).connect(this.meter);
    this.samples = new Float32Array(2048);
    this.context.resume();
    return true;
  }

  /** The loudest sample just now, 0 to 1. */
  peak() {
    this.meter.getFloatTimeDomainData(this.samples);
    return this.samples.reduce((max, v) => Math.max(max, Math.abs(v)), 0);
  }

  listen(on) {
    if (!this.stream) return;
    if (on) this.meter.connect(this.context.destination);
    else this.meter.disconnect();
  }

  stop() {
    this.turn++;
    stop(this.stream);
    this.context?.close();
    this.stream = this.context = null;
  }
}
