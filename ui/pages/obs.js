// Handing looks and effects to OBS Studio. One connection for all pages.
import { say } from "./names.js";

export function obs({ invoke, toast }) {
  let status = null; // the last known state of OBS, or null while not connected

  /** `wanted()` gives { effects, lut }, `found(applied)` takes over what OBS already has. */
  return function page(group, { device, name, hardware, wanted, found, action, redraw, before }) {
    let source = "";
    let applied = null;
    let busy = false;
    const list = () => (group === "camera" ? status.cameras : status.microphones);

    /** Asks OBS something, one thing at a time. A lost connection brings the form back. */
    async function ask(job, done) {
      if (busy) return;
      busy = true;
      redraw();
      try {
        await job();
        if (done) toast(typeof done === "function" ? done() : done);
      } catch (e) {
        toast(say(e));
        status = await invoke("obs_status").catch(() => null);
      }
      busy = false;
      redraw();
    }
    async function read(next) {
      source = next;
      applied = null;
      redraw();
      if (!next) return;
      const got = await invoke("obs_read", { group, source: next });
      if (source === next) applied = got;
    }
    const only = async () => { if (status && list().length === 1) await read(list()[0]); };
    const connect = (port, password) => ask(async () => {
      status = await invoke("obs_connect", { port, password });
      localStorage.setItem("obs-port", port);
      await only();
    });
    const apply = (what, done) => ask(async () => { applied = await invoke("obs_apply", { group, source, ...what }); }, done);
    // OBS may have been closed, or changed, since the last visit.
    if (status) ask(async () => { status = await invoke("obs_status"); await only(); });

    return () => {
      if (!status) return [
        { id: "how", type: "note", text: "In OBS, open Tools, WebSocket Server Settings and turn the server on. Show Connect Info has the password. It is used once and never stored." },
        { id: "login", type: "login", port: localStorage.getItem("obs-port") ?? 4455, disabled: busy, action: { label: "Connect to OBS", run: connect } }];
      const names = list();
      const has = !!applied && Object.keys(applied.effects).length > 0;
      const word = group === "camera" ? "camera" : "microphone";
      return [
        { id: "obs", type: "text", label: "OBS", value: `Connected, ${status.version}` },
        !names.length && { id: "create", type: "actions", label: `No ${word} source yet`, disabled: busy, note: hardware ? `Adds ${device} to the scene that is open in OBS. OBS then turns it on.` : "Add one in OBS, then connect again.",
          actions: [hardware && { label: "Add it to OBS", primary: true, run: () => ask(async () => { status = await invoke("obs_create_source", { group, name }); await only(); }) }] },
        names.length > 0 && { id: "source", type: "select", label: "Source in OBS", value: source, disabled: busy, options: [{ id: "", label: "Choose" }, ...names.map((n) => ({ id: n, label: n }))], set: (n) => ask(() => read(n)),
          note: applied?.others ? `It has ${applied.others} other ${applied.others === 1 ? "filter" : "filters"}, which Desktopus leaves alone.` : "" },
        source && before?.(),
        source && { id: "apply", type: "actions", disabled: busy, actions: [{ label: action, primary: true, disabled: !applied, run: () => apply(wanted(), "OBS has it. Every setting was checked.") }] },
        source && { id: "change", type: "actions", disabled: busy || !has, actions: [{ label: "Take it out", run: () => apply({ effects: {}, lut: null }, "Desktopus' filters are gone from this source.") }, { label: "Use what OBS has", run: () => found(applied) }] },
        group === "camera" && (status.virtual_camera === null ? { id: "virtual", type: "note", text: "This OBS has no virtual camera." }
          : { id: "virtual", type: "toggle", label: "Virtual camera", value: status.virtual_camera, disabled: busy, note: "For Zoom, Discord and others: choose OBS Virtual Camera there.",
            set: (on) => ask(async () => { status = await invoke("obs_virtual_camera", { on }); }, () => (status.virtual_camera ? "The virtual camera is on." : "The virtual camera is off.")) }),
        { id: "leave", type: "actions", actions: [{ label: "Disconnect", disabled: busy, run: () => ask(async () => { await invoke("obs_disconnect"); status = null; }) }] }];
    };
  };
}
