// Where a model stands in a picture. Shared by the live view and the pictures on cards, so that one turns into the other.
/** Half of what is seen at the model, in its own units, for a frame that is `aspect` times as wide as high. */
export const reach = (fit, aspect) => Math.max(fit[1], fit[0] / aspect) * 1.12;
/** The part of a card the model is framed in: above the name. */
export const cardFrame = (w, h, foot = h > 250 ? 92 : h * 0.21) => ({ x: 0, y: Math.min(6, h * 0.02), w, h: h - foot });
/** Pixels for one unit, and the middle of the model, in a frame. */
export const scaleIn = (rect, fit) => ({ unit: rect.h / 2 / reach(fit, rect.w / rect.h), x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 });
/** Pictures of models are this large, on wide cards too, so that no shadow is cut. */
export const PICTURE = { h: 370, foot: 78, narrow: 500, wide: 760 };
export const WIDE = new Set(["keyboard", "tablet"]);
/** The frames of the shipped pictures in assets/stills, as in generic.js. */
export const FITS = { keyboard: [2, 1.12], mouse: [1.18, 0.98], controller: [1.95, 1.5], headset: [1.5, 1.32], mic: [0.95, 1.14], webcam: [1.22, 0.86], speaker: [0.98, 1], interface: [1.6, 0.95], pad: [1.3, 1.12], tablet: [1.95, 1.42], monitor: [1.5, 1.2], other: [1.5, 0.95] };
