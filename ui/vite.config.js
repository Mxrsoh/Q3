import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Tauri sert l'interface depuis ui/dist ; en développement, Vite sur le port 5173.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  envPrefix: ['VITE_'],
  build: { target: 'es2022', chunkSizeWarningLimit: 1500 },
});
