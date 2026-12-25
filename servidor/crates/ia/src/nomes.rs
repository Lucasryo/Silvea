//! Palavras para separar gente do resto da frase. Quem já tem ficha se confere no banco: estas listas servem para
//! quem ainda não tem, porque a recepção escreve o nome em minúscula.

/// Nomes e sobrenomes comuns no Brasil, sem acento. O que também é palavra do dia a dia da clínica fica de fora.
pub const NOMES: &str = "\
abel abigail abreu adailton adalberto adelaide adelia ademar ademir adilson adriana adriano adriele \
agatha agnaldo agnes aguiar aida ailton alan alana albano alberto albuquerque alcantara alcides alda aldo \
alessandra alessandro alex alexandra alexandre alexsandro alfredo alice aline alisson allan almeida almir \
aloisio altair alvaro alvarenga alves alzira amanda amaral amelia amorim ana anabela anderson andrade \
andre andrea andreia andressa andreza angela angelica angelina angelo anita anna antonia antonieta \
antonio aparecida aparecido araci aragao araujo ariane arlete arlindo armando arnaldo arthur artur assis \
assuncao augusta augusto aurea aurelio aurora ayla azevedo baptista barbara barbosa barreto barros bastos \
batista beatriz benedita benedito benicio benjamin bento bernardes bernardo betania bezerra bia bianca \
bittencourt borges braga brandao breno brito bruna bruno bueno caetano caio caldeira camargo camila \
camilo campos candida candido carla carlos carmem carmen carolina caroline carvalho cassia cassiano \
castro catarina cavalcante cavalcanti cecilia celia celina celso cesar chagas cicera cicero claudete \
claudia claudio cleber cleide cleiton cleonice cleusa clovis coelho conceicao cordeiro correa correia \
cosme coutinho cristiane cristiano cristina cunha custodio dagmar daiana daiane daise dalva damasceno \
damiao daniel daniela daniele danilo dantas davi david debora deise deivid denis denise diana diego dilma \
dinah dirce diogo domingos donizete dora doris douglas duarte dulce dutra eder edgar edilson edison edite \
edmilson edna edson eduarda eduardo elaine elder eliana eliane elias eliete elisa elisabete elisangela \
eliseu eliza elizabete elizabeth eloa eloisa elton elza emanuel emanuelle emerson emilia emilio emilly \
enzo erica erick erika ernesto esteves esther ester estela eugenia eugenio eunice eva evandro evelyn \
everton ezequiel fabiana fabiano fabio fabiola fabricio fagundes farias fatima felicia felipe felix \
fernanda fernandes fernando ferraz ferreira figueiredo filipe flavia flavio florencia fonseca francisca \
francisco franciele frederico freire freitas furtado gabriel gabriela gabrielle galvao garcia genivaldo \
george geovana geraldo geralda gilberto gilda gilmar gilson giovana giovanna giovanni gisele giselle \
glaucia gleice gloria godoi goes gomes goncalves graziela gregorio guedes guilherme guimaraes gustavo \
heitor helder helena helio heloisa henrique hercilia heraldo hilda hugo humberto iara ida igor ilda ilma \
ines ingrid iolanda iracema irene irineu isaac isabel isabela isabella isabelle isadora isaura isis \
ismael israel italo ivan ivana ivanildo ivete ivone izabel jacira jackson jacqueline jaime jair jairo \
jamile janaina jandira jane janete jaqueline jean jeferson jefferson jennifer jessica joana joao joaquim \
joaquina joel joice jonas jonatas jonathan jordana jorge jose josefa josefina josiane josue joyce juan \
juarez julia juliana juliano julieta julio junqueira juraci jurema jussara kaique kamila karen karina \
karine karla katia kauan kaua keila kelly kleber laercio laila lais lara larissa laura lauro lavinia \
lazaro lea leandro leila lemos leo leonardo leonor leopoldo leticia lia lidia ligia lilian liliane lima \
lina linda lindalva lineu lisboa livia lopes lorena lorenzo lourdes lourenco lourival luan luana lucas \
lucca lucia luciana luciano luciene lucilene lucinda lucio luis luisa luiz luiza luna luzia lydia macedo \
machado maciel madalena magali magalhaes magda magno maia maicon maira manoel manoela manuel manuela mara \
marcela marcelo marcia marcio marcos margarete margarida maria mariana mariane marilda marilene marilia \
marina marinho mario marisa mariza marlene marli marques marta martins mateus matheus matias matilde \
matos maura mauricio mauro maysa meire meireles melissa melo mendes mendonca menezes mercedes mesquita \
micaela michel michele michelle miguel milena milton miranda miriam moacir moises monica monteiro moraes \
morais moreira moura mourao muniz murilo nadia nadir nair natalia natanael natasha nathalia neide neiva \
nelson neusa neuza newton nicolas nicole nilda nilson nilton nilza nivaldo noemi nogueira norma novais \
nubia nunes odete ofelia olga oliveira olivia omar orlando osmar osvaldo oswaldo otavio otto pablo \
pacheco paiva paloma pamela patricia paula paulina paulo pedro peixoto pereira peres perez pietra pietro \
pimenta pimentel pinheiro pires poliana prado priscila queiroz quiteria rafael rafaela raimunda raimundo \
raissa ramiro ramon ramos raquel raul rayane rebeca regiane regina reginaldo reinaldo renan renata renato \
rezende ribeiro ricardo rita roberta roberto rocha rodolfo rodrigo rodrigues rogerio romulo ronaldo rosa \
rosana rosane rosangela rosario rose roseli rosemary rosilene rosimeire rossana rubens rui ruth sabrina \
salete salles salvador samanta samara samuel sandra sandro santana santiago santos saraiva sarah saulo \
sebastiana sebastiao selma sergio severino sheila sidney silas silva silvana silveira silverio silvia \
silvio simone siqueira soares socorro sofia solange sonia sophia souza sousa stella suelen sueli suely \
susana suzana tadeu taina tais talita tamara tania tarcisio tatiana tatiane tavares teixeira telma \
teodoro teresa tereza teresinha terezinha thais thales thalita thiago tiago theo tobias toledo tomas \
ulisses vagner valdeci valdemar valdir valentim valentina valeria valerio valter vanda vanderlei \
vanderson vanessa vania vasconcelos vera veronica vianna vicente victor victoria vidal vieira vilela \
vilma vinicius virginia vitor vitoria viviane wagner wallace walter wanda wanderley wellington wesley \
william willian wilma wilson yago yara yasmin yuri zelia zilda zuleica";

/// Palavra de pedido, de agenda e de consultório. Sozinha nunca é nome: escondida, a frase perderia o sentido.
pub const COMUNS: &str = "\
o a os as um uma uns umas de do da dos das em no na nos nas ao aos para pra pro pras pros por pelo pela \
com sem sob sobre e ou mas que se como quando onde quem qual quais quanto quanta quantos quantas porque \
pois ate desde entre apos antes depois durante contra ja ainda so mais menos muito muita muitos muitas \
pouco pouca todo toda todos todas tudo nada algum alguma alguns algumas nenhum nenhuma outro outra outros \
outras mesmo mesma mesmos mesmas cada tambem nao sim talvez favor obrigado obrigada oi ola ei ai la aqui \
ali entao agora hoje ontem anteontem amanha cedo tarde noite manha madrugada dia semana semanas mes meses \
ano anos hora horas minuto minutos min meia meio quinzena bimestre semestre feira domingo segunda terca \
quarta quinta sexta sabado janeiro fevereiro abril maio junho julho agosto setembro outubro novembro \
dezembro proximo proxima proximos proximas passado passada anterior seguinte vem fim final comeco inicio \
dias eu tu voce voces ele ela eles elas gente me te lhe meu minha meus minhas seu sua seus suas dele dela \
deles delas nosso nossa isso isto esse essa esses essas este esta estes estas aquele aquela aquilo ser \
sou eh era foi vai vou vamos ir indo estou estao tou to ta tao estava ter tem tenho temos tinha haver ha \
houve faz fazer faca feito fazendo fez fica ficar ficou pode poder podia poderia consegue conseguir quero \
quer queria querem querendo gostaria preciso precisa precisar precisamos precisando deve dever deveria \
deu dar dou passa passar passou passe marca marcar marque marcado marcada marcados marcadas marcando \
agenda agendar agende agendado agendada agendamento agendamentos agendas encaixa encaixar encaixe \
encaixes remarca remarcar remarque remarcado remarcou reagenda reagendar reagende desmarca desmarcar \
desmarque desmarcado cancela cancelar cancele cancelado cancelada cancelou adia adiar adie adianta \
adiantar antecipa antecipar muda mudar mude mudou troca trocar troque transfere transferir puxa puxar \
joga jogar bota botar bote poe ponha coloca colocar coloque deixa deixar deixe tira tirar tire apaga \
apagar abre abrir abra fecha fechar feche bloqueia bloquear bloqueie bloqueio libera liberar livre livres \
vaga vagas horario horarios folga ferias almoco almocar reuniao congresso feriado intervalo periodo \
retorno retornos retornar volta voltar volte voltou consulta consultas avaliacao avaliacoes reavaliacao \
procedimento procedimentos sessao sessoes atendimento atendimentos atende atender primeira ultimo ultima \
ultimos ultimas vez vezes urgente urgencia emergencia particular convenio convenios plano planos receita \
receitas receitar receite prescreve prescrever prescreva prescricao renova renovar renove repete repetir \
repita remedio remedios medicamento medicamentos medicacao atestado atestados comparecimento declaracao \
laudo laudos relatorio relatorios afasta afastar afastamento exame exames pedido pedidos solicita \
solicitar solicite solicitacao pede pedir peca pediu encaminha encaminhar encaminhe encaminhamento manda \
mandar mande mandou envia enviar envie emite emitir emita gera gerar gere cria criar crie prepara \
preparar prepare imprime imprimir imprima impressao ver veja ve olha olhar mostra mostrar mostre busca \
buscar procura procurar acha achar ficha fichas prontuario historico cadastro cadastra cadastrar \
documento documentos papel papeis comprovante comprovantes recibo recibos folha assina assinar recebe \
receber receba recebi recebeu recebido recebemos recebimento paga pagar pague pago pagou paguei pagamento \
pagamentos cobra cobrar cobre cobranca cobrancas lanca lancar lance despesa despesas gasto gastos gastei \
gastou conta contas valor reais real centavos dinheiro pix cartao credito debito boleto transferencia \
parcela parcelas parcelado entrada saida desconto nota notas fiscal caixa aluguel luz agua internet \
limpeza material fornecedor mercado devendo devedor divida vencido vencida atrasado atrasada atraso \
atrasar atrasei atrasando vence vencer vencimento orcamento orcamentos seguro recado recados avisa avisar \
avise aviso avisando fala falar fale falando diz dizer diga dizendo lembra lembrar lembre lembrete anota \
anotar anote tarefa tarefas mensagem mensagens whatsapp zap confirma confirmar confirme confirmacao \
confirmado confirmada confirmou liga ligar ligue ligou ligacao responde responder chama chamar chame \
chegou chegar chega chego chegando sai sair saiu entra entrar entrou espera esperar esperando aguarda \
aguardando falta faltou faltar faltaram baixa baixar estoque usei usar usou usa use gastar comprar compra \
compre comprei acabou acabando repor pacote pacotes caixas unidade unidades par pares duzia frasco \
frascos rolo rolos luva luvas seringa seringas agulha agulhas ampola ampolas gaze mascara mascaras vacina \
vacinas conferir confere conferiu equipe recepcao financeiro enfermagem gerencia secretaria recepcionista \
enfermeira enfermeiro medico medica dentista psicologo psicologa nutricionista veterinario veterinaria \
esteticista fonoaudiologo fonoaudiologa doutor doutora dr dra enf sr sra srta senhor senhora dona \
paciente pacientes pessoa pessoas cliente clientes crianca bebe mae pai filho filha irmao irma marido \
esposa avo tio tia tutor tutora animal animais cachorro cachorra gato gata cao racao banho tosa clinica \
consultorio sala salas predio casa trabalho escola laboratorio farmacia hospital posto nome telefone \
celular numero cpf rg email endereco idade nascimento novo nova novos novas antigo antiga dor dores febre \
gripe tosse garganta cabeca costas joelho ombro coluna lombar perna pernas braco bracos mao maos pe pes \
olho olhos ouvido ouvidos nariz boca dente dentes barriga estomago peito pele pescoco quadril tornozelo \
punho cotovelo alergia alergias pressao diabetes ansiedade cirurgia cirurgias curativo curativos virose \
doente doenca mal melhor pior melhorou piorou causa motivo sintoma sintomas tratamento dieta repouso \
jejum avaliar mg ml mcg ui kg cm comprimido comprimidos cp capsula capsulas gota gotas creme pomada \
xarope spray colher injecao injetavel uso continuo via oral necessario noturno refeicao refeicoes comer \
deitar acordar narina tomar tome soro hemograma hemogramas completo glicemia glicada hemoglobina tsh \
colesterol fracoes triglicerides lipidograma perfil lipidico urina fezes eas urocultura creatinina ureia \
tgo tgp raio raios rx radiografia ultrassom ultrassonografia usg ressonancia tomografia ecg eletro \
eletrocardiograma eco ecocardiograma mamografia endoscopia colonoscopia densitometria vitamina ferritina \
pcr psa holter mapa espirometria panoramica periapical parasitologico coagulograma audiometria sangue \
abdome abdominal torax cranio total direito direita esquerdo esquerda bilateral rotina cardio \
cardiologista cardiologia clinico geral ortopedista ortopedia pediatra pediatria neuro neurologista \
endocrino gineco ginecologista obstetra psiquiatra dermato fisioterapeuta fisioterapia fisio fono \
nutricao nutri odonto oftalmo otorrino vascular angiologista reumato gastro geriatra terapeuta terapia \
ocupacional estetica botox preenchimento canal extracao protese implante aparelho manutencao clareamento \
especialista primeiro terceiro mil porcento avulso extra logo rapido pouquinho bem certo certa ok bom boa \
problema problemas duvida coisa coisas jeito lista resumo quantidade tipo sempre nunca acho sabe sei \
saber ajuda ajudar errado errada certinho resultado resultados pronto pronta teste veio vieram vindo vir \
viajou viajar viagem tiver partir topa mundo antigos antigas recesso aniversario diaria diarias resina \
acido hialuronico acao toxina aberta aberto abriu aceita aceito acima acontece aconteceu acorda acordo \
adiante ajusta ajuste alta alto altura amostra anestesia anotado aparece apareceu aparelhos aperto aplica \
aplicada apoio arquivo arquivos arruma arrumar assim assinada assinado assinatura assunto atendeu \
atendido atendidos atras atrasa atrasadas atrasados autoclave avisada avisou avulsa bairro baixo barra \
bola braquete branco cabe cadeira cai caiu camera caminho campanha canais caneta canto carta cartoes caso \
casos cedinho certos certeza chamada chamadas chance chave chaves cheia cheio cima cirurgico classe cnpj \
cobrado codigo combina combinado computador comum conforme consegui contato contatos contrato contratos \
controle conversa conversar copia cor corpo corrige corta corte costuma cuida cuidado cuidados curso \
curto custa custo dado dados daquele daquela dedo dedos dentro depende dessa desse desta deste desfaz \
desfazer desliga detalhe devolve diario diferenca diferente digital direto disse dita documentacao dose \
doses duas dois economico emitida emitido empresa empresas energia engano entendi entrega entregar \
entregou enviada enviado equipamento erro escada especial espaco esquece esqueceu esqueci etiqueta \
etiquetas eventos exemplo explica familia farmaceutico fechado fechada feita feitas feitos ferramenta \
festa filme filtro filtros foco fone fora forma forte foto fotos frase frente funciona funcionario \
funcionaria funcionando grande grave grupo grupos guarda guardar guia guias historia ideia igual imagem \
imagens importante imposto impressora impressoras inclui informacao inteira inteiro irmaos janela janta \
lado largura leitura leva levar levou letra lei liberado licenca ligada ligado limite limpar limpo linha \
link listas local longe longo loja lugar lugares maior manter maquina maquininha marcas medida medidas \
medir memoria menor mensal mesa metade mexer microfone minimos modelo moldes molde monta moto motoboy \
movimento mudanca mudancas negocio nele nela nessa nesse nesta neste nivel numa num obito onibus oculos \
oficial olhei onda opcao ordem orientacao orientacoes paciencia pagina palavra parada parado parar parou \
parecer parte partes particulares passo pasta pecas pega pegar pegou perda perdeu perdi pergunta \
perguntar perguntou perguntas permissao perto pesar peso planilha ponta ponto pontos porta portas \
possivel posso prato prazo preco precos precisou preenche preencher preferencia prefere preparo presenca \
presencial principal prioridade produto produtos professora professor profissional profissionais programa \
protocolo proteses prova quadro qualquer quebrada quebrado quebrou quente queixa questao rascunho razao \
recarga recebida rede refaz refazer registra registrar registro registros regra remarcacao reserva \
reservar resolve resolver resolveu resposta respondeu responsavel restante retira retirar retirou roupa \
roteiro saldo salario salva saude segura seguranca senha separa separar servico servicos sexo silencio \
simples sinal sistema situacao sobra sobrou social solto sumiu suco suspenso tabela tamanho taxa taxas \
tecnico tecnica tela televisao tempo tentar tentei tentou termo termos texto tinta titulo toca toma \
tomada tomou tomando topo toque traz trazer trouxe treinamento turno uniforme usada usado usuario valida \
valido valores varias varios vazio vazia velha velho venda vender verdade verificar viu visita visitas \
vista visto vivo voz xerox zero sozinho sozinha segundo tentando cheque comanda gaveta geladeira lencol \
toalha papelao alcool algodao esparadrapo cateter kit bilirrubina calcio potassio sodio magnesio zinco \
ferro insulina hormonio hormonios testosterona progesterona estradiol prolactina cortisol amilase lipase \
albumina proteina creatina plaquetas leucocitos eletrolitos antibiograma cultura biopsia citologia \
papanicolau preventivo toxicologico dengue covid hepatite sifilis hiv gravidez beta hcg troponina ddimero \
vhs fan minimo maximo quase ambos cafe junto juntos juntas separado silvea daqui ninguem alguem embora \
confirmando cobrando pedindo perguntando marcou marcaram pagando transito preso presa carro chuva cheguei \
termina terminar terminou terminei comeca comecar comecou acaba acabar";

/// O fim das palavras de especialidade, exame e doença. Nome de gente não acaba assim.
pub const FINS: [&str; 16] = [
    "logia",
    "logista",
    "logo",
    "terapia",
    "terapeuta",
    "iatra",
    "iatria",
    "grafia",
    "grama",
    "scopia",
    "ometria",
    "patia",
    "algia",
    "ectomia",
    "plastia",
    "cilina",
];

/// Depois destas, com ou sem artigo, quase sempre vem alguém.
pub const CHAMA_GENTE: [&str; 56] = [
    "marca",
    "marcar",
    "marque",
    "agenda",
    "agendar",
    "agende",
    "encaixa",
    "encaixar",
    "encaixe",
    "remarca",
    "remarcar",
    "remarque",
    "reagenda",
    "reagendar",
    "reagende",
    "desmarca",
    "desmarcar",
    "desmarque",
    "cancela",
    "cancelar",
    "cancele",
    "adia",
    "adiar",
    "muda",
    "mudar",
    "troca",
    "trocar",
    "bota",
    "botar",
    "poe",
    "ponha",
    "coloca",
    "colocar",
    "passa",
    "passar",
    "puxa",
    "avisa",
    "avisar",
    "avise",
    "cobra",
    "cobrar",
    "chama",
    "chamar",
    "chame",
    "lembra",
    "encaminha",
    "encaminhar",
    "encaminhe",
    "afasta",
    "afastar",
    "atende",
    "atender",
    "confirma",
    "confirmar",
    "ligar",
    "liga",
];

/// Tratamento: o que vem colado é nome.
pub const TRATA: [&str; 19] = [
    "dona", "seu", "sr", "sra", "srta", "senhor", "senhora", "dr", "dra", "doutor", "doutora", "paciente",
    "crianca", "bebe", "tutor", "tutora", "nome", "chamado", "chamada",
];

/// Ligação antes do nome: "para a", "do", "com o".
pub const LIGA: [&str; 11] = ["para", "pra", "pro", "ao", "do", "da", "com", "de", "e", "pela", "pelo"];

/// Quem abre a frase e faz isto é gente: "fulana quer remarcar".
pub const AGE: [&str; 20] = [
    "quer",
    "precisa",
    "vai",
    "pediu",
    "ligou",
    "nao",
    "chegou",
    "vem",
    "faltou",
    "volta",
    "cancelou",
    "pagou",
    "veio",
    "deve",
    "esta",
    "ta",
    "confirmou",
    "saiu",
    "remarcou",
    "mandou",
];
