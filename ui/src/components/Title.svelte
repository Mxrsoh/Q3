<script>
  // Grand titre : le dernier mot passe en vert quand il y en a plusieurs.
  let { text = '' } = $props();
  const parts = $derived.by(() => {
    const t = String(text).trim();
    const i = t.lastIndexOf(' ');
    return i > 0 ? [t.slice(0, i + 1), t.slice(i + 1)] : [t, ''];
  });
</script>

<h1>{parts[0]}{#if parts[1]}<span class="hl">{parts[1]}</span>{/if}</h1>
