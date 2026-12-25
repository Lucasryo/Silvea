<script lang="ts">
  import { video } from './equipe.svelte';
  import Painel from './Painel.svelte';
</script>

<!-- Fora da consulta, o vídeo anda junto: a conversa não cai porque a pessoa foi ver a agenda. -->
{#if video.lig && !video.postos}<Painel fora />{/if}
