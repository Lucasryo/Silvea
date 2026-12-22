//! O comercial e a sala de espera no desfazer. O funil, as campanhas e o plano da clínica já têm a própria volta: aqui
//! só fica dito onde ela está. A chamada na televisão volta pelo motor, na área da agenda.

use nucleo::desfazer::{
    Area,
    Rota::{self, Passo, Sem},
};

const CONTATO: &str =
    "O contato volta de etapa, de texto e de responsável na própria ficha. A história dele fica.";
const CAMPANHA: &str = "Recolher tira da fila o que ainda não saiu. O que já saiu não volta.";
const PLANO: &str = "Tem volta própria, que cuida das mensalidades: cancelar e reabrir.";
const TELA: &str = "Desligue ou ligue de novo na lista de televisões.";

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/contatos", Sem("Entrou por engano: apague, com o motivo.")),
    ("PUT", "/contatos/{id}", Sem(CONTATO)),
    ("POST", "/contatos/{id}/etapa", Sem(CONTATO)),
    ("POST", "/contatos/{id}/passos", Sem("A anotação faz parte da história. Errou, escreva outra.")),
    ("POST", "/contatos/{id}/paciente", Sem("Tem volta própria: soltar separa o contato do paciente.")),
    ("POST", "/contatos/{id}/soltar", Sem("Ligue de novo ao mesmo paciente.")),
    ("POST", "/contatos/{id}/apagar", Sem("A pessoa pediu para sair: os dados dela somem de vez.")),
    ("PUT", "/origens/{id}", Sem("O nome e o uso mudam de novo quando quiser.")),
    ("PUT", "/origens/{id}/gastos/{mes}", Sem("O valor do mês muda de novo quando quiser.")),
    ("PUT", "/campanhas/{id}", Sem("Rascunho: muda de novo até preparar.")),
    ("POST", "/campanhas/{id}/preparar", Sem(CAMPANHA)),
    ("POST", "/campanhas/{id}/recolher", Sem("Prepare de novo.")),
    (
        "PUT",
        "/clube/planos/{id}",
        Sem("O plano muda de novo quando quiser. Quem já entrou fica com o preço que assinou."),
    ),
    ("POST", "/clube/adesoes", Sem(PLANO)),
    ("PUT", "/clube/adesoes/{id}/pessoas/{paciente_id}", Sem("Tire ou ponha a pessoa de novo.")),
    ("POST", "/clube/adesoes/{id}/renovar", Sem(PLANO)),
    ("POST", "/clube/adesoes/{id}/cancelar", Sem(PLANO)),
    ("POST", "/clube/adesoes/{id}/reabrir", Sem(PLANO)),
    ("POST", "/clube/adesoes/{id}/usos", Sem("Tem volta própria: o uso desfeito volta para o saldo.")),
    ("POST", "/clube/usos/{id}/desfazer", Sem("Já é a volta. Registre o uso de novo.")),
    ("POST", "/chamadas", Passo(&["compromisso.chamou"])),
    ("POST", "/chamadas/{id}/tirar", Passo(&["compromisso.tirou_da_tela"])),
    ("POST", "/telas/ligar", Sem(TELA)),
    ("PATCH", "/telas/{id}", Sem("O nome e o recado mudam de novo quando quiser.")),
    ("POST", "/telas/{id}/desligar", Sem(TELA)),
    ("POST", "/tv", Sem("Só mostra o código na televisão. Nada muda antes de alguém ligar.")),
    ("POST", "/p/aqui", Sem("Só abre o link de chegada. A chegada volta na agenda.")),
];

pub fn area() -> Area {
    Area::nova("comercio", &[], &[], ROTAS)
}
