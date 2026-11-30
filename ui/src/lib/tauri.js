// Pont vers le cœur Rust. Hors de l'appli (navigateur), tout est désactivé proprement.

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export async function call(cmd, args) {
  if (!isTauri) throw new Error('Disponible uniquement dans l’application');
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke(cmd, args);
}

export async function on(event, cb) {
  if (!isTauri) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen(event, (e) => cb(e.payload));
}

/** Décompresse un JSON gzip (ArrayBuffer ou Blob). */
export async function gunzipJson(data) {
  const blob = data instanceof Blob ? data : new Blob([data]);
  const stream = blob.stream().pipeThrough(new DecompressionStream('gzip'));
  return JSON.parse(await new Response(stream).text());
}

/** Recherche d'une mise à jour ; renvoie la version disponible ou null. */
export async function checkUpdate() {
  if (!isTauri) return null;
  const { check } = await import('@tauri-apps/plugin-updater');
  return check();
}

export async function installUpdate(update, onProgress) {
  let total = 0;
  let done = 0;
  await update.downloadAndInstall((e) => {
    if (e.event === 'Started') total = e.data.contentLength || 0;
    if (e.event === 'Progress') done += e.data.chunkLength;
    onProgress?.(total ? done / total : null);
  });
  const { relaunch } = await import('@tauri-apps/plugin-process');
  await relaunch();
}

/** Ouvre une adresse dans le navigateur du système (page d'un mod, par exemple). */
export async function openExternal(url) {
  if (!/^https?:\/\//i.test(url)) return;
  if (!isTauri) {
    window.open(url, '_blank', 'noopener');
    return;
  }
  const { openUrl } = await import('@tauri-apps/plugin-opener');
  await openUrl(url);
}
