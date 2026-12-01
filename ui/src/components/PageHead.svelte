<script>
  // En-tête de page : grand titre, trait vert, actions à droite.
  import Title from './Title.svelte';
  let { title, children = null } = $props();
</script>

<header class="phead">
  <Title text={title} />
  <span class="rule"></span>
  {#if children}<div class="acts">{@render children()}</div>{/if}
</header>

<style>
  .acts { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; justify-content: flex-end; }
</style>
