// What every page does on load, for the pages with no script of their own to
// do it: the Add-ons page and the reader guide.
//
// The appearance (theme, wallpaper, panel opacity) is chosen on /play but
// belongs to the device, so it has to be put on every page; a page that skips
// this shows the default palette while the player wears another.
//
// The header's status pill says whether the local server is answering. The
// start page reports more than that and /play reports the cartridge, so both
// fill the pill themselves and only mark it data-auto here when they do not.

import { mountTheme } from "/theme.js";

mountTheme();

const state = document.getElementById("link-state");
const label = document.getElementById("link-label");

/** Ask the server whether it is there, and say so in the header. */
export async function checkServer() {
  if (!state || !label) return;
  let up = false;
  try {
    up = (await fetch("/api/health")).ok;
  } catch {
    up = false;
  }
  state.dataset.state = up ? "live" : "error";
  label.textContent = up ? "server up" : "server not answering";
  return up;
}

if (state?.dataset.auto === "server") {
  checkServer();
  // Coming back to the tab after restarting the server should be enough.
  addEventListener("focus", () => {
    if (state.dataset.state === "error") checkServer();
  });
}
