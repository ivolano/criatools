import { defineConfig } from 'vite';

// Porta fixa: o Tauri espera o frontend em http://localhost:1420 no modo dev.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    target: 'es2020',
    outDir: 'dist',
  },
});
