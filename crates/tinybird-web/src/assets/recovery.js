// One automatic checkpoint in this browser, kept in IndexedDB.
export const RECOVERY_INTERVAL = 30_000;
// The key the checkpoint is stored under. Checkpoints used to be kept per
// account, and "guest" was the signed-out one; keeping the name means a
// checkpoint written before still restores.
export const RECOVERY_OWNER = 'guest';
export const observationKey = (owner, game) => `tinybird:observations:${owner}:${game.game_code}:${game.revision}`;

export async function fingerprint(bytes) {
  return [...new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))].map(x => x.toString(16).padStart(2, '0')).join('');
}

async function database() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open('tinybird-recovery', 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore('checkpoints');
      request.result.createObjectStore('roms');
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
    request.onblocked = () => reject(new Error('Close other tinyBird tabs and try again.'));
  });
}

export async function readRecovery(owner) {
  const db = await database();
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(['checkpoints', 'roms']);
      const checkpoint = tx.objectStore('checkpoints').get(owner);
      const rom = tx.objectStore('roms').get(owner);
      tx.oncomplete = () => resolve(checkpoint.result ? { ...checkpoint.result, rom: rom.result?.bytes } : null);
      tx.onabort = tx.onerror = () => reject(tx.error);
    });
  } finally { db.close(); }
}

export async function writeRecovery(owner, checkpoint, rom) {
  const db = await database();
  try {
    await new Promise((resolve, reject) => {
      const tx = db.transaction(['checkpoints', 'roms'], 'readwrite');
      const checkpoints = tx.objectStore('checkpoints'), roms = tx.objectStore('roms');
      const previous = checkpoints.get(owner);
      previous.onsuccess = () => {
        if (previous.result?.savedAt > checkpoint.savedAt) return;
        if (previous.result?.romHash !== checkpoint.romHash) roms.put({ hash: checkpoint.romHash, bytes: rom }, owner);
        checkpoints.put(checkpoint, owner);
      };
      tx.oncomplete = resolve;
      tx.onabort = tx.onerror = () => reject(tx.error ?? new Error('Browser storage is unavailable.'));
    });
  } finally { db.close(); }
}

export async function validateRecovery(record, bios) {
  if (!record || record.version !== 1 || !(record.rom instanceof Uint8Array) || !(record.state instanceof Uint8Array)) throw new Error('This recovery checkpoint is incomplete or from an unsupported version.');
  if (await fingerprint(record.rom) !== record.romHash) throw new Error('The recovery ROM is damaged or does not match.');
  if (await fingerprint(record.state) !== record.stateHash) throw new Error('The recovery state is damaged.');
  const code = String.fromCharCode(...record.rom.slice(0xac, 0xb0));
  if (code !== record.game.game_code || record.rom[0xbc] !== record.game.revision) throw new Error('The game or revision does not match this checkpoint.');
  const biosHash = bios ? await fingerprint(bios) : null;
  if (biosHash === record.biosHash) return;
  // Three different problems, and each has a different way out. The common
  // one is the first: the page loaded while the local server was down, so
  // no BIOS arrived, and the checkpoint is fine.
  if (record.biosHash && !biosHash) throw new Error(BIOS_MISSING);
  if (!record.biosHash) throw new Error(BIOS_NOT_USED);
  throw new Error(BIOS_DIFFERENT);
}

export const BIOS_MISSING = 'This checkpoint was saved with the GBA BIOS, and none is loaded. Check that the tinyBird server is running with gba_bios.bin beside it, or choose the BIOS under Audio & video, then try again.';
export const BIOS_NOT_USED = 'This checkpoint was saved without a BIOS, so it cannot continue now that one is loaded.';
export const BIOS_DIFFERENT = 'This checkpoint was saved with a different BIOS from the one loaded now.';
