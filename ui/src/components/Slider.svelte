<script>
  // Curseur couplé à un champ numérique ; unité affichée en petit.
  let { value = $bindable(), min = 0, max = 100, step = 1, unit = '', id } = $props();
  const pct = $derived(`${((Math.min(max, Math.max(min, +value || 0)) - min) / (max - min)) * 100}%`);
</script>

<div class="sl">
  <input type="range" {min} {max} {step} bind:value style="--p:{pct}" aria-labelledby={id} />
  <input class="n" type="number" {min} {max} {step} bind:value {id} />
  {#if unit}<span class="unit">{unit}</span>{/if}
</div>

<style>
  .sl { display: grid; grid-template-columns: 1fr 64px auto; align-items: center; gap: 10px; }
  .n { width: 64px; text-align: right; }
</style>
