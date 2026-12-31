import '../app.css';
import './abrir.css';
import { gotaNoToque } from '../pecas/toque';
import { mount } from 'svelte';
import { cuidaDasPecas } from '../nucleo/pecaVelha';
import Abrir from './Abrir.svelte';
import Achar from './Achar.svelte';

// O que falta aqui já diz no lugar. Com a senha escrita a página espera, e sem nada escrito se atualiza.
cuidaDasPecas('/abrir/');
// Só no endereço `abrir`. Nos outros, esta porta não existe.
if (location.hostname.startsWith('abrir.')) mount(new URLSearchParams(location.search).has('achar') ? Achar : Abrir, { target: document.getElementById('app')! });
else location.replace('/');
gotaNoToque();
