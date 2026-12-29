"""A paisagem de cada artigo do site: uma por página, nenhuma repetida. Grava em `web/src/vitrine/artigos`, com a origem.

Uso: python -I ferramentas/vitrine_artigos.py PASTA [caminho...]. Na pasta ficam os panoramas do Poly Haven em JPG (CC0).
Sem caminho, refaz também o `ORIGEM.md`. Precisa de numpy e pillow, este com AVIF.
"""
import importlib.util
import pathlib
import sys

import numpy as np
from PIL import Image

aqui = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('capas', aqui / 'capas.py')
capas = importlib.util.module_from_spec(spec)
spec.loader.exec_module(capas)

# caminho do artigo: (panorama, rumo)
FOTOS = {
    'lista-espera': ('aarfontein_dawn_2', 45),
    'indicadores-de-consultorio-de-saude': ('forest_grove', 135),
    'recepcao': ('noordhoek_sunset_2', 45),
    'backup-de-dados-consultorio': ('aarfontein_sunrise', 45),
    'autonoma-organizacao': ('gamrig', 45),
    'domiciliar-organizacao': ('pansy_shell_bank', 45),
    'agenda-dois-locais': ('alkantstrand_sunrise', -135),
    'bloquear-horario-na-agenda-clinica': ('goegap', -135),
    'agenda-de-profissional-de-dois-dias': ('phalzer_forest_01', 45),
    'paciente-sem-hora-marcada-recepcao': ('arboretum', 45),
    'treinamento-recepcao-clinica-semana': ('gum_trees', -135),
    'manual-de-rotina-da-clinica': ('promenade_de_vidy', 45),
    'consultorio-compartilhado-organizacao': ('autumn_forest_01', -135),
    'aluguel-de-sala-por-hora-clinica': ('ticknock_04', -135),
    'seguranca-senha-clinica': ('river_rocks', 45),
    'guardar-senhas-equipe-clinica': ('autumn_forest_04', -135),
    'computador-compartilhado-recepcao-seguranca': ('ivy_beach_afternoon', -135),
    'recesso-clinica-aviso-pacientes': ('river_walk_2', -135),
    'ferias-do-profissional-agenda': ('seal_point_rocks', 135),
    'mensagem-de-aniversario-paciente': ('ivy_beach_dawn', -45),
    'separar-financas-pessoais-da-clinica': ('salt_rock_beach_dusk', 45),
    'organizar-documentos-fiscais-clinica': ('bergen', -45),
    'formas-de-pagamento-clinica': ('ivy_beach_overcast', 135),
    'testar-sistema-clinica-equipe': ('seal_point_rocks', -135),
    'sistema-lento-clinica': ('blau_river', -135),
    'quando-contratar-recepcionista': ('ivy_beach_sunrise', -45),
    'paciente-idoso-sem-celular-clinica': ('sisulu', -45),
    'clinica-sem-internet-o-que-fazer': ('blaubeuren_outskirts', 45),
    'novo-profissional-na-clinica-comunicacao': ('je_gray_02', 45),
    'encaixe-de-retorno-na-agenda-medica': ('snowy_forest_path_01', -45),
    'tempo-de-consulta-medica-primeira-e-retorno': ('cape_recife_rock_pools', 45),
    'paciente-atrasado-na-consulta-medica': ('lago_disola', 135),
    'agenda-medica-particular-e-convenio': ('spooky_bamboo_morning', -135),
    'conferir-agenda-do-dia-clinica': ('countrytrax_midday', -45),
    'horario-vazio-na-agenda-medica': ('lush_dirt_path', 45),
    'agenda-de-sala-compartilhada-clinica': ('stierberg_sunrise', 45),
    'confirmacao-de-consulta-medica': ('dark_autumn_forest', 45),
    'como-escrever-evolucao-medica': ('mission_rocks_beach', -45),
    'organizar-exames-do-paciente': ('the_lost_city', -135),
    'lista-de-medicamentos-em-uso-continuo': ('dresden_moat', -45),
    'retorno-com-exames-consulta-medica': ('monbachtal_riverbank', -135),
    'alterar-nome-do-paciente-no-prontuario': ('ticknock_04', -45),
    'recibo-para-reembolso-de-consulta': ('dry_meadow', -135),
    'acompanhamento-de-paciente-cronico': ('noordhoek_sunset', 135),
    'busca-ativa-de-paciente': ('wilderness_beach', 45),
    'sala-de-espera-consultorio': ('emmarentia', 45),
    'fluxo-de-atendimento-clinica': ('moodies_well_overlook', 45),
    'trocar-de-sistema-de-clinica': ('witsand_mossy_beach', -45),
    'prontuario-em-papel-ou-eletronico': ('epping_forest_02', 45),
    'o-que-levar-na-primeira-consulta-medica': ('mossy_forest', -135),
    'check-up-preventivo-registro-medico': ('witsand_rocky_beach', 45),
    'vacinas-do-adulto-prontuario': ('felsenlabyrinth', -45),
    'resumo-de-alta-anexar-prontuario': ('near_the_river_01', -135),
    'check-up-executivo-organizacao': ('xanderklinge', -45),
    'agenda-pequena-cirurgia-consultorio': ('flower_hillside', 45),
    'kit-de-procedimentos-consultorio': ('noordhoek_sunset', 45),
    'resumo-clinico-para-outro-medico': ('aarfontein_pan', 45),
    'agenda-medica-lotada-limite': ('forest_slope', -135),
    'atendimento-telefonico-consultorio': ('ocean_view_lookout', 135),
    'inventario-consultorio-odontologico': ('alkantstrand_dawn', -135),
    'agenda-odontologica-por-procedimento': ('geislingen_an_der_steige', -45),
    'retorno-de-limpeza-dental-lembrete': ('pathway_morning', -135),
    'armazenar-radiografia-consultorio': ('alkantstrand_sunset', -135),
    'controle-de-trabalho-do-protetico': ('green_sanctuary', 45),
    'orientacao-pos-consulta-dentista': ('pond', 135),
    'urgencia-odontologica-agenda': ('autumn_crossing', 135),
    'consultorio-odontologico-com-dois-dentistas': ('hausdorf_meadow', -135),
    'comissao-protetico-controle': ('arboretum', -45),
    'implantar-sistema-consultorio-odontologico': ('autumn_forest_02', -45),
    'odontograma-digital-ou-papel': ('ingwe_beach_dusk', -135),
    'taxa-de-aprovacao-orcamento-odontologico': ('river_walk_1', -45),
    'dentista-que-atende-sozinho': ('autumn_ground', -45),
    'registrar-contato-com-paciente': ('ivy_beach_boulders', -45),
    'agenda-ortodontia-retornos': ('salt_rock_beach_cloudy', -45),
    'odontopediatria-agenda-organizacao': ('belfast_open_field', -135),
    'auxiliar-de-saude-bucal-rotina': ('ivy_beach_dunes', 135),
    'remarcar-pacientes-imprevisto-consultorio': ('salt_rock_beach_sunrise', 45),
    'acompanhamento-paciente-cronico-veterinario': ('birchwood', -45),
    'emergencia-clinica-veterinaria-agenda': ('ivy_beach_rock_shelf', -135),
    'atendimento-veterinario-domiciliar': ('shady_patch', -45),
    'retorno-veterinario-lembrete': ('blaubeuren_hillside', -135),
    'acompanhamento-animal-idoso': ('ivy_beach_tidal_pools', -45),
    'transferir-prontuario-veterinario': ('snowy_forest', -135),
    'prontuario-animal-adotado': ('blue_grotto', -45),
    'pos-operatorio-veterinario-acompanhamento': ('jongersfontein_rocks_2', -45),
    'clinica-equina-agenda': ('snowy_forest_path_02', 45),
    'castracao-agenda-retorno': ('cliffside', 45),
    'exames-de-sangue-animal-serie': ('lakeside_dawn', 45),
    'escala-plantao-veterinario': ('steinbach_field', -45),
    'primeiro-ano-do-filhote-consultas': ('crystal_falls', -135),
    'agenda-banho-e-tosa-clinica': ('lythwood_field', 45),
    'retorno-de-manutencao-estetica': ('stream', -45),
    'faltas-sessao-fisioterapia': ('dikhololo_sunset', -45),
    'agenda-fonoaudiologia-crianca': ('misty_pines', -135),
    'agenda-retorno-nutricionista': ('thompsons_beach_overlook', 45),
    'agenda-fisioterapia-sala-aparelho': ('dry_hay_field', -135),
    'exame-audiologico-arquivo': ('monks_forest', 45),
    'nutricionista-consultorio-e-empresa': ('tiergarten', -135),
    'manutencao-podologia-agenda': ('dry_orchard_meadow', -45),
    'faltas-na-terapia-lembrete': ('moodies_well', -45),
    'atendimento-fisioterapia-em-grupo': ('witsand_beach_overlook', 45),
    'materiais-terapia-fonoaudiologia': ('epping_forest_01', 45),
    'estagiario-nutricao-consultorio': ('mosselbay', -135),
    'podologia-em-instituicao-de-idosos': ('witsand_rocks', -135),
    'agenda-psicologo-sessoes-semanais': ('evening_meadow', -135),
    'recibo-clinica-de-estetica': ('nature_reserve_forest', 45),
    'revisao-pos-alta-fonoaudiologia': ('woods', -45),
    'nutricionista-dentro-de-academia': ('fish_eagle_hill', -45),
    'remarcar-sessao-de-terapia': ('near_the_river_02', -135),
    'retorno-cliente-apos-pacote': ('aarfontein_sunrise', -135),
    'manutencao-aparelhos-fisioterapia': ('evening_meadow', 45),
    'intervalo-entre-sessoes-psicologo': ('moodies_well', 45),
    'terapia-ocupacional-grupo-criancas': ('witsand_rocky_beach', -135),
    'programa-de-indicacao-clinica-estetica': ('emmarentia', 135),
    'melhor-horario-atendimento-fisioterapia': ('monbachtal_riverbank', 45),
    'agenda-sessoes-curtas-fonoaudiologia': ('tiergarten', 45),
    'diario-alimentar-fotos': ('dry_hay_field', 135),
    'registro-da-sessao-no-mesmo-dia': ('lakeside_dawn', -135),
    'terapia-ocupacional-em-casa-organizacao': ('the_lost_city', 45),
    'campanha-clinica-estetica-agenda': ('cliffside', -45),
    'agenda-pilates-clinico': ('je_gray_02', -135),
    'retomar-acompanhamento-nutricional': ('snowy_forest_path_02', -135),
    'kit-pos-procedimento-estetica': ('blau_river', 45),
    'ginastica-laboral-registro': ('ivy_beach_dawn', 45),
    'escala-profissionais-sala-estetica': ('shady_patch', 135),
    'fisioterapia-dermatofuncional-registro': ('autumn_meadow', -45),
    'fidelidade-clinica-estetica': ('herkulessaulen', 135),
    'clinica-escola-fisioterapia-agenda': ('promenade_de_vidy', -45),
    'lancamento-procedimento-clinica': ('autumn_forest_01', 45),
}
LARGO, ALTO, TETO = 1200, 900, 56 * 1024

ORIGEM = """# De onde vêm as paisagens dos artigos

Recortes de panoramas do Poly Haven, https://polyhaven.com, em CC0 1.0 (domínio público): uso comercial livre, sem crédito obrigatório. Licença em https://polyhaven.com/license.

Refazer: baixar os panoramas em JPG numa pasta e rodar `python -I ferramentas/vitrine_artigos.py PASTA`.

| Artigo | Panorama |
|---|---|
"""


def main() -> None:
    pasta = pathlib.Path(sys.argv[1])
    saida = aqui.parent / 'web/src/vitrine/artigos'
    saida.mkdir(exist_ok=True)
    so = sys.argv[2:]
    for nome, (pano, rumo) in FOTOS.items():
        if so and nome not in so:
            continue
        foto = np.asarray(Image.open(pasta / f'{pano}.jpg').convert('RGB'))
        im = Image.fromarray(np.clip(capas.recorta(foto, rumo, 3, 74, LARGO * 2, ALTO * 2), 0, 255).astype(np.uint8))
        im = capas.amansa(im.resize((LARGO, ALTO), Image.LANCZOS), 1.06, 0.94)
        # Mata e areia pesam mais que céu: a qualidade desce até caber.
        for q in (52, 44, 37, 31, 26, 21, 17):
            im.save(saida / f'{nome}.avif', quality=q, speed=5)
            if (saida / f'{nome}.avif').stat().st_size <= TETO:
                break
        print(nome, q, (saida / f'{nome}.avif').stat().st_size // 1024, flush=True)
    if not so:
        (saida / 'ORIGEM.md').write_text(ORIGEM + ''.join(f'| `{n}` | https://polyhaven.com/a/{p} |\n' for n, (p, _) in FOTOS.items()), encoding='utf-8')


if __name__ == '__main__':
    main()
