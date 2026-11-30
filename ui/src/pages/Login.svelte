<script>
  import { app, backend, refresh } from '../lib/state.svelte.js';

  let mode = $state('login');
  let email = $state('');
  let password = $state('');
  let pseudo = $state('');
  let busy = $state(false);
  let error = $state(null);

  async function submit(e) {
    e.preventDefault();
    busy = true;
    error = null;
    try {
      app.user =
        mode === 'login'
          ? await backend.signIn(email.trim(), password)
          : await backend.signUp(email.trim(), password, pseudo.trim());
      await refresh();
    } catch (err) {
      error = err.message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="wrap">
  <form class="card" onsubmit={submit}>
    <div class="head">
      <span class="mark">Q3</span>
      <p class="muted">Duels chrono sur Assetto Corsa</p>
    </div>
    <div class="seg full">
      <button type="button" class:active={mode === 'login'} onclick={() => ((mode = 'login'), (error = null))}>Se connecter</button>
      <button type="button" class:active={mode === 'signup'} onclick={() => ((mode = 'signup'), (error = null))}>Créer un compte</button>
    </div>
    {#if mode === 'signup'}
      <div class="field">
        <label for="ps">Pseudo</label>
        <input id="ps" bind:value={pseudo} maxlength="20" required placeholder="Affiché dans les classements" />
      </div>
    {/if}
    <div class="field">
      <label for="email">E-mail</label>
      <input id="email" type="email" autocomplete="username" bind:value={email} required />
    </div>
    <div class="field">
      <label for="pw">Mot de passe</label>
      <input id="pw" type="password" autocomplete={mode === 'login' ? 'current-password' : 'new-password'} minlength="6" bind:value={password} required />
    </div>
    {#if error}<p class="err">{error}</p>{/if}
    <button class="cta" type="submit" disabled={busy}>
      {busy ? 'Un instant…' : mode === 'login' ? 'Se connecter' : 'Créer mon compte'}
    </button>
    <p class="faint small">Tu restes connecté ensuite.</p>
  </form>
</div>

<style>
  .wrap { height: 100%; display: grid; place-items: center; }
  form { width: 360px; display: flex; flex-direction: column; gap: 14px; padding: 28px; }
  .head { margin-bottom: 4px; }
  .mark { font-weight: 600; font-size: 26px; border-bottom: 2px solid var(--accent); }
  .head p { margin-top: 8px; }
  .full { display: flex; }
  .full button { flex: 1; }
  .err { color: var(--danger); font-size: 13px; }
  .small { font-size: 12px; }
</style>
