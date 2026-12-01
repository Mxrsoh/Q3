<script>
  // Pictogrammes de la barre latérale, au trait.
  let { name, size = 18 } = $props();
  const P = {
    accueil: 'M3 10.5 12 3l9 7.5M5.5 8.5V21h13V8.5M10 21v-6h4v6',
    evenements: 'M5 21V3.5M5 4h12l-2.5 4L17 12H5',
    telemetrie: 'M2 12h4l3-7 4 14 3-7h6',
    setups: 'M14.7 6.3a4 4 0 0 0-5.4 5.2L3 17.8 6.2 21l6.3-6.3a4 4 0 0 0 5.2-5.4l-2.6 2.6-2.5-.6-.6-2.5z',
    championnat: 'M7 4h10v5a5 5 0 0 1-10 0zM7 6H4v2a3 3 0 0 0 3 3M17 6h3v2a3 3 0 0 1-3 3M12 14v4M8 21h8M9 18h6',
    reglages: 'M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1',
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={P[name]} />
</svg>
