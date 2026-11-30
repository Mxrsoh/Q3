// État global de l'interface et synchronisation des tours locaux.

import { createBackend, DEMO_CONTENT } from './backend.js';
import { isTauri, call, on } from './tauri.js';

export const backend = createBackend();

export const app = $state({
  page: 'accueil',
  /** Événement ouvert dans l'onglet Événements (null : liste). */
  eventId: null,
  /** Création ou modification d'un événement en cours ({} : nouveau). */
  editing: null,
  /** Contenu installé (voitures, circuits, météos) ; null si inconnu. */
  content: null,
  contentError: null,
  toast: null,
  user: null,
  ready: false,
  loading: false,
  error: null,
  profiles: [],
  laps: [],
  setups: [],
  events: [],
  championships: [],
  /** État de l'enregistreur (AC ou simulateur). */
  recorder: null,
  /** Tours en attente d'envoi. */
  queue: 0,
  syncing: false,
  lastSyncError: null,
  /** Tours à comparer en télémétrie. */
  compare: { a: null, b: null },
  theme: document.documentElement.dataset.theme || 'light',
  now: Date.now(),
});

export function driverName(id) {
  return app.profiles.find((p) => p.id === id)?.pseudo ?? 'Pilote';
}

export function isMe(id) {
  return app.user?.id === id;
}

export function setTheme(t) {
  app.theme = t;
  document.documentElement.dataset.theme = t;
  try {
    localStorage.setItem('q3.theme', t);
  } catch {}
}

export function toast(text, kind = 'ok') {
  app.toast = { text, kind };
  setTimeout(() => {
    if (app.toast?.text === text) app.toast = null;
  }, 6000);
}

export function openEvent(id) {
  app.eventId = id;
  app.editing = null;
  app.page = 'evenements';
}

/** Voitures, circuits et météos installés : lus dans le jeu, ou simulés hors application. */
export async function loadContent(refresh = false) {
  if (!isTauri) {
    app.content = DEMO_CONTENT;
    return;
  }
  try {
    app.content = await call('ac_content', { refresh });
    app.contentError = null;
  } catch (e) {
    app.content = null;
    app.contentError = String(e);
  }
}

/** Quick Play : écrit la session de l'événement et lance Assetto Corsa. */
export async function quickPlay(ev, carId, skin) {
  if (!isTauri) {
    toast('Quick Play : disponible dans l’application Windows.', 'warn');
    return;
  }
  const car = ev.cars.find((c) => c.id === carId) ?? ev.cars[0];
  try {
    localStorage.setItem(`q3.qp.${ev.id}`, JSON.stringify({ car: car.id, skin }));
  } catch {}
  toast(`Lancement : ${car.name} sur ${ev.track.name}…`);
  try {
    await call('quick_play', {
      event: { id: ev.id, cars: ev.cars.map((c) => c.id), track: ev.track.id, layout: ev.track.layout || '', allowed_tyres_out: ev.conditions?.allowed_tyres_out ?? 2 },
      launch: {
        car: car.id,
        skin: skin || '',
        track: ev.track.id,
        layout: ev.track.layout || '',
        driver_name: driverName(app.user?.id),
        conditions: ev.conditions,
      },
    });
  } catch (e) {
    toast(String(e), 'warn');
  }
}

export function lastChoice(evId) {
  try {
    return JSON.parse(localStorage.getItem(`q3.qp.${evId}`) || 'null');
  } catch {
    return null;
  }
}

export async function refresh() {
  app.loading = true;
  try {
    const d = await backend.loadAll();
    app.profiles = d.profiles;
    app.laps = d.laps;
    app.setups = d.setups;
    app.events = d.events;
    app.championships = d.championships;
    app.error = null;
  } catch (e) {
    app.error = `Chargement impossible : ${e.message}`;
  } finally {
    app.loading = false;
  }
}

// Rafraîchissements regroupés : plusieurs changements rapprochés = un seul rechargement.
let pending = null;
function scheduleRefresh() {
  clearTimeout(pending);
  pending = setTimeout(refresh, 400);
}

let syncing = false;
/** Envoie les tours de la file locale, un par un ; un échec laisse le tour en file. */
export async function syncQueue() {
  if (!isTauri || syncing) return;
  syncing = true;
  app.syncing = true;
  try {
    const queue = await call('queue_list');
    app.queue = queue.length;
    if (backend.mode !== 'supabase') return;
    for (const lap of queue) {
      const gz = lap.has_telemetry ? await call('lap_telemetry_gz', { id: lap.id }) : null;
      await backend.uploadLap(lap, gz);
      await call('queue_mark_synced', { id: lap.id });
      app.queue = Math.max(0, app.queue - 1);
    }
    app.lastSyncError = null;
  } catch (e) {
    app.lastSyncError = e.message || String(e);
  } finally {
    syncing = false;
    app.syncing = false;
  }
}

let started = false;
/** Démarrage après connexion : données, temps réel, enregistreur, file d'envoi. */
export async function start() {
  if (started) return;
  started = true;
  await Promise.all([refresh(), loadContent()]);
  backend.subscribe(() => scheduleRefresh());
  backend.ping().catch(() => {});

  if (isTauri) {
    app.recorder = await call('recorder_status').catch(() => null);
    on('recorder-status', (s) => (app.recorder = s));
    on('lap-recorded', async () => {
      await syncQueue();
      scheduleRefresh();
    });
    await syncQueue();
    setInterval(syncQueue, 60_000);
  }
  setInterval(() => (app.now = Date.now()), 30_000);
}

export async function init() {
  app.user = await backend.currentUser();
  backend.onAuth((u) => {
    app.user = u;
    if (u) start();
  });
  app.ready = true;
  if (app.user) start();
}
