// The capture tool the runners call, with `screencapture`'s arguments: the system's, or the one
// `E2E_SCREENCAPTURE` names.

const NAMED = process.env.E2E_SCREENCAPTURE;

export const SCREENCAPTURE = NAMED || "/usr/sbin/screencapture";

/** The format of a capture that is converted afterwards: TIFF, which the system's tool writes
 * faster than PNG; a tool `E2E_SCREENCAPTURE` names is asked for PNG. */
export const RAW_FORMAT = NAMED ? "png" : "tiff";
