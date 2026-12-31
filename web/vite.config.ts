import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';
import { geraSite, paraRobos } from './ferramentas/site.mjs';

const aqui = (f: string): string => fileURLToPath(new URL(f, import.meta.url));

/** O mapa do site, o `robots.txt`, o `llms.txt` e os moldes do que vem do painel saem ao lado das páginas, e o servidor os entrega na raiz do domínio. */
const robos: Plugin = {
  name: 'silvea-robos',
  apply: 'build',
  generateBundle() {
    for (const [nome, source] of Object.entries(paraRobos(true))) this.emitFile({ type: 'asset', fileName: `vitrine/${nome}`, source });
  },
};

export default defineConfig(({ command }) => ({
  plugins: [svelte(), robos],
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
    // Seis portas: a equipe, o celular do paciente em /p, a televisão da sala em /tv, a plataforma, a abertura em /abrir e a vitrine, que é o site público, com as páginas que `ferramentas/site.mjs` escreve. Uma não baixa nada da outra.
    rollupOptions: { input: { equipe: aqui('index.html'), paciente: aqui('p/index.html'), plataforma: aqui('plataforma/index.html'), tv: aqui('tv/index.html'), // O teste lê as páginas direto, sem escrever por cima das de quem está compilando.
      ...(process.env.VITEST ? {} : geraSite(command === 'build' ? '/' : '/vitrine/')), abrir: aqui('abrir/index.html') } },
  },
  server: {
    allowedHosts: ['.localhost'],
    // A clínica vem do endereço: o Host segue como o navegador mandou.
    proxy: {
      '/api': { target: process.env.SILVEA_API ?? 'http://127.0.0.1:8080', changeOrigin: false },
    },
  },
  test: { include: ['src/**/*.test.ts'], environment: 'node' },
}));
