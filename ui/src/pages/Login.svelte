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
      <span class="slash"></span>
      <span class="logo">Q<span class="hl">3</span></span>
      <span class="tagline">Duels chrono</span>
    </div>
    <div class="tabs">
      <button type="button" class="tab" class:on={mode === 'login'} onclick={() => ((mode = 'login'), (error = null))}>Connexion</button>
      <button type="button" class="tab" class:on={mode === 'signup'} onclick={() => ((mode = 'signup'), (error = null))}>Créer un compte</button>
    </div>
    <div class="in body">
      {#if mode === 'signup'}
        <div class="field">
          <label for="ps">Pseudo</label>
          <input id="ps" bind:value={pseudo} maxlength="20" required />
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
    </div>
  </form>
</div>

<style>
  .wrap {
    height: 100%;
    display: grid;
    place-items: center;
    background-image: linear-gradient(var(--bg-grid) 1px, transparent 1px), linear-gradient(90deg, var(--bg-grid) 1px, transparent 1px);
    background-size: 44px 44px;
  }
  form { width: 380px; border-top: 3px solid var(--accent); }
  .head { display: flex; align-items: center; gap: 8px; padding: 26px 24px 18px; }
  .slash { width: 8px; height: 30px; background: var(--accent); transform: skewX(-16deg); margin-right: 2px; }
  .logo { font-family: var(--display); font-weight: 800; font-style: italic; font-size: 36px; line-height: 1; }
  .logo .hl { color: var(--accent); }
  .tagline { font-family: var(--display); font-weight: 600; font-size: 12px; letter-spacing: 0.2em; text-transform: uppercase; color: var(--text-3); margin-left: 8px; margin-top: 6px; }
  .tabs { padding: 0 12px; }
  .tabs .tab { flex: 1; }
  .body { display: flex; flex-direction: column; gap: 16px; padding: 22px 24px 26px; }
  .err { color: var(--danger); font-size: 13px; }
  .cta { margin-top: 6px; }
</style>
