import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  // Sem isto o Svelte carrega a versão de servidor nos testes.
  resolve: process.env.VITEST ? { conditions: ['browser'] } : {},
  build: {
    target: 'es2022',
    assetsDir: 'pecas',
    // Nada embutido: a CSP só aceita arquivo nosso.
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    manifest: true,
    reportCompressedSize: false,
  },
  server: {
    allowedHosts: ['.localhost'],
    // A clínica vem do endereço: o Host segue como o navegador mandou.
    proxy: {
      '/api': { target: process.env.SILVEA_API ?? 'http://127.0.0.1:8080', changeOrigin: false },
    },
  },
  test: { include: ['src/**/*.test.ts'], environment: 'node' },
});
