// Tests for the checks that run before an automatic checkpoint is restored.
//
//   node --test crates/tinybird-web/src/assets/recovery.test.mjs
//
// A checkpoint records which BIOS its state was saved against. When the page
// loaded while the local server was down, no BIOS arrived, and the refusal
// used to read "needs the same BIOS used when it was saved", as if the
// person had swapped BIOS files. These pin each case to its own message.

import { strict as assert } from "node:assert";
import test from "node:test";

import {
  BIOS_DIFFERENT,
  BIOS_MISSING,
  BIOS_NOT_USED,
  fingerprint,
  validateRecovery,
} from "./recovery.js";

const BIOS = new Uint8Array(16384).fill(1);
const OTHER_BIOS = new Uint8Array(16384).fill(2);

/** A minimal ROM whose header carries game code "BPRE", revision 0. */
function rom() {
  const bytes = new Uint8Array(0x200);
  bytes.set([..."BPRE"].map((c) => c.charCodeAt(0)), 0xac);
  return bytes;
}

async function checkpoint(bios) {
  const romBytes = rom();
  const state = new Uint8Array([1, 2, 3]);
  return {
    version: 1,
    rom: romBytes,
    state,
    romHash: await fingerprint(romBytes),
    stateHash: await fingerprint(state),
    biosHash: bios ? await fingerprint(bios) : null,
    game: { game_code: "BPRE", revision: 0 },
  };
}

test("the BIOS it was saved with restores", async () => {
  await validateRecovery(await checkpoint(BIOS), BIOS);
});

test("a checkpoint saved without a BIOS restores without one", async () => {
  await validateRecovery(await checkpoint(null), null);
});

test("no BIOS loaded says so, rather than calling it a different BIOS", async () => {
  await assert.rejects(validateRecovery(await checkpoint(BIOS), null), {
    message: BIOS_MISSING,
  });
  assert.match(BIOS_MISSING, /server is running/);
});

test("a BIOS loaded for a checkpoint saved without one is its own case", async () => {
  await assert.rejects(validateRecovery(await checkpoint(null), BIOS), {
    message: BIOS_NOT_USED,
  });
});

test("a different BIOS is still refused", async () => {
  await assert.rejects(validateRecovery(await checkpoint(BIOS), OTHER_BIOS), {
    message: BIOS_DIFFERENT,
  });
});
