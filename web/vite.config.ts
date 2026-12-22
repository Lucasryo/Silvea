import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const aqui = (f: string): string => fileURLToPath(new URL(f, import.meta.url));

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
    // Duas portas: a equipe e, em /p, o celular do paciente, que não baixa nada do sistema.
    rollupOptions: { input: { equipe: aqui('index.html'), paciente: aqui('p/index.html') } },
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
