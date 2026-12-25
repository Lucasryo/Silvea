"""Faz de conta que é o que um sistema antigo exporta, para ver e testar a mudança.

Uso: python ferramentas/exemplo_mudanca.py saida.zip [pacientes]
Todo nome, telefone, CPF e texto é inventado e sai sempre igual: a semente é fixa.
"""

import csv
import datetime as dt
import io
import random
import struct
import sys
import zipfile
import zlib

NOMES = "Ana Bento Caio Dora Elisa Fábio Gilda Heitor Iara Joel Kátia Lauro Mila Nuno Olga Plínio Quésia Rui Selma Túlio Úrsula Vando Wanda Ximena Yuri Zilda".split()
MEIOS = "Alves Barros Campos Dantas Esteves Freire Galvão Hora Inácio Jardim Klein Leme Moura Neves Oliva Porto Queiroz Ramos Seabra Toledo Uchôa Vidal".split()
FINS = "Amoreira Brandão Carvalhal Damasceno Espíndola Figueira Guimarães Horta Itapuã Jatobá Limoeiro Macieira Nogueira Oliveira Pereira Quintela Ribeira Salgueiro Teixeira Videira".split()
CONVENIOS = ["", "", "", "Plano Aurora", "Saúde Poente", "Particular"]
ALERGIAS = ["", "", "", "Nega", "Dipirona", "Penicilina, Iodo", "Látex", "Amoxicilina (vermelhidão)"]
REMEDIOS = ["", "", "", "Losartana 50 mg", "Metformina 850 mg; Sinvastatina 20 mg", "Levotiroxina 50 mcg"]
FRASES = [
    "Refere melhora desde a última consulta.", "Dorme bem e se alimenta bem.", "Queixa de dor leve ao esforço, sem piora.",
    "Exame físico sem alterações.", "Pressão 12 por 8.", "Orientada sobre hábitos e retorno.", "Mantida a conduta.",
    "Solicitados exames de rotina.", "Trouxe exames, dentro do esperado.", "Retorno em 60 dias.",
]


def cpf(s):
    n = [s.randrange(10) for _ in range(9)]
    for _ in range(2):
        r = sum(x * p for x, p in zip(n, range(len(n) + 1, 1, -1))) * 10 % 11
        n.append(0 if r == 10 else r)
    return "{}{}{}.{}{}{}.{}{}{}-{}{}".format(*n)


def foto(cor):
    """Um PNG pequeno, de uma cor só, sem biblioteca nenhuma."""
    lado = 160
    linhas = b"".join(b"\0" + bytes(cor) * lado for _ in range(lado))
    peca = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    cab = struct.pack(">IIBBBBB", lado, lado, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + peca(b"IHDR", cab) + peca(b"IDAT", zlib.compress(linhas)) + peca(b"IEND", b"")


def exame(texto):
    """Um PDF de uma página, com uma linha escrita."""
    corpo = f"BT /F1 16 Tf 60 760 Td ({texto}) Tj ET".encode("latin-1", "replace")
    pecas = [
        b"<< /Type /Catalog /Pages 2 0 R >>", b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        b"<< /Length %d >>\nstream\n%s\nendstream" % (len(corpo), corpo),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    sai, onde = bytearray(b"%PDF-1.4\n"), []
    for i, p in enumerate(pecas, 1):
        onde.append(len(sai))
        sai += b"%d 0 obj\n%s\nendobj\n" % (i, p)
    x = len(sai)
    sai += b"xref\n0 6\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % o for o in onde)
    return bytes(sai + b"trailer << /Size 6 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF" % x)


def lista(linhas, codigo="cp1252", sep=";"):
    s = io.StringIO()
    csv.writer(s, delimiter=sep, lineterminator="\r\n").writerows(linhas)
    return s.getvalue().encode(codigo, "replace")


def main(saida, quantos=420):
    s = random.Random(20261221)
    hoje = dt.date.today()
    br = lambda d: d.strftime("%d/%m/%Y")
    gente = []
    for i in range(quantos):
        nome = f"{s.choice(NOMES)} {s.choice(MEIOS)} {s.choice(FINS)}"
        gente.append((1000 + i, nome, hoje - dt.timedelta(days=s.randrange(700, 32000))))
    pac = [["Código", "Nome", "CPF", "Data de Nascimento", "Celular", "E-mail", "Convênio", "Alergias", "Medicamentos em uso", "Nome do Responsável", "Parentesco", "Como nos conheceu"]]
    evo = [["Código do Paciente", "Paciente", "Data", "Hora", "Profissional", "Evolução"]]
    fin = [["Código", "Código do Paciente", "Paciente", "Descrição", "Valor", "Vencimento", "Data de Pagamento", "Forma de Pagamento", "Situação"]]
    age = [["Data", "Hora", "Duração", "Código do Paciente", "Paciente", "Profissional", "Tipo", "Status"]]
    quem = ["Dra. Marina Falcão", "Dr. Davi Arantes", "Dr. Rui Prado"]
    for c, nome, nasc in gente:
        crianca = (hoje - nasc).days < 6570
        pac.append([c, nome, "" if crianca or s.random() < 0.2 else cpf(s), br(nasc), f"(11) 9{s.randrange(8000, 9999)}-{s.randrange(10000):04}", "", s.choice(CONVENIOS), s.choice(ALERGIAS), "" if crianca else s.choice(REMEDIOS), f"{s.choice(NOMES)} {nome.split()[-1]}" if crianca else "", "Mãe" if crianca else "", s.choice(["Indicação", "Internet", "Convênio", ""])])
        dia = hoje - dt.timedelta(days=s.randrange(20, 90))
        for _ in range(s.randrange(1, 9)):
            medico = s.choice(quem)
            evo.append([c, nome, br(dia), f"{s.randrange(8, 18):02}:{s.choice(['00', '30'])}", medico, "<p>" + "</p><p>".join(s.sample(FRASES, 4)) + "</p>"])
            valor = s.choice([180, 250, 320])
            fin.append([len(fin), c, nome, "Consulta", f"R$ {valor},00", br(dia), br(dia), s.choice(["Pix", "Dinheiro", "Cartão de crédito"]), "Pago"])
            dia -= dt.timedelta(days=s.randrange(40, 200))
    # O que costuma dar errado, para a prova ter o que dizer.
    evo.append(["", "Ninguém Conhecido", br(hoje), "", quem[0], "Paciente que não está na lista."])
    evo.append([gente[0][0], gente[1][1], br(hoje), "", quem[0], "O código é de um e o nome é de outro."])
    fin.append([len(fin), gente[2][0], gente[2][1], "Retorno", "R$ 100,00", br(hoje), "", "", "Cancelado"])
    d, n = hoje + dt.timedelta(days=30), 0
    while n < 60:
        d += dt.timedelta(days=1)
        if d.weekday() > 4:
            continue
        for h in range(8, 18):
            for q in quem:
                if s.random() < 0.3 and n < 60:
                    c, nome, _ = s.choice(gente)
                    age.append([br(d), f"{h:02}:00", 30, c, nome, q, s.choice(["Consulta", "Retorno"]), "Confirmado"])
                    n += 1
    with zipfile.ZipFile(saida, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("Exportacao/Pacientes.csv", lista(pac))
        z.writestr("Exportacao/Evolucoes.csv", lista(evo, "utf-8", ","))
        z.writestr("Exportacao/Agendamentos.csv", lista(age))
        z.writestr("Exportacao/Contas a receber.csv", lista(fin))
        for i, (c, nome, _) in enumerate(gente[:24]):
            if i % 2:
                z.writestr(f"Exportacao/Fotos/{c} - {nome}/foto.png", foto((235, 200 + i, 170 + 2 * i)))
            else:
                z.writestr(f"Exportacao/Exames/{nome} hemograma.pdf", exame(f"Hemograma de exemplo, {c}"))
        z.writestr("Exportacao/Fotos/sem dono.png", foto((200, 200, 200)))
        z.writestr("Exportacao/leia-me.docx", b"formato que a Silvea nao le")
    print(f"{len(gente)} pacientes, {len(evo) - 1} evoluções, {len(age) - 1} horários, {len(fin) - 1} contas em {saida}")


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 420)
