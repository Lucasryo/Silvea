import '../app.css';
import './p.css';
import { mount } from 'svelte';
import { pega } from './porta';
import P from './P.svelte';

// Antes de qualquer pedido: o segredo sai da barra de endereço e do histórico.
const tem = pega();
addEventListener('hashchange', () => location.hash && location.reload());
mount(P, { target: document.getElementById('app')!, props: { tem } });
