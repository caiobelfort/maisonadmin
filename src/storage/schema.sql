CREATE TABLE pessoa (
    id TEXT PRIMARY KEY NOT NULL, nome TEXT NOT NULL, nascimento TEXT NOT NULL, cpf TEXT UNIQUE);
CREATE TABLE pessoa_telefone (
    id TEXT PRIMARY KEY NOT NULL, pessoa_id TEXT NOT NULL REFERENCES pessoa(id),
    numero TEXT NOT NULL, tem_whatsapp INTEGER NOT NULL CHECK(tem_whatsapp IN (0,1)),
    UNIQUE(pessoa_id, numero));
CREATE TABLE pessoa_email (
    id TEXT PRIMARY KEY NOT NULL, pessoa_id TEXT NOT NULL REFERENCES pessoa(id),
    endereco TEXT NOT NULL COLLATE NOCASE, UNIQUE(pessoa_id, endereco));
CREATE TABLE professor (
    pessoa_id TEXT PRIMARY KEY NOT NULL REFERENCES pessoa(id));
CREATE TABLE turma (
    id TEXT PRIMARY KEY NOT NULL, professor_id TEXT REFERENCES professor(pessoa_id),
    nome TEXT NOT NULL, valor REAL NOT NULL CHECK(valor >= 0),
    categoria TEXT NOT NULL, posicao INTEGER NOT NULL UNIQUE);
CREATE TABLE matricula (
    pessoa_id TEXT PRIMARY KEY NOT NULL REFERENCES pessoa(id),
    responsavel_id TEXT REFERENCES pessoa(id),
    responsavel_financeiro_id TEXT REFERENCES pessoa(id),
    cadastrada_em TEXT NOT NULL, taxa_centavos INTEGER CHECK(taxa_centavos >= 0));
CREATE TABLE inscricao_turma (
    id TEXT PRIMARY KEY NOT NULL, aluno_id TEXT NOT NULL REFERENCES matricula(pessoa_id),
    turma_id TEXT NOT NULL REFERENCES turma(id), posicao INTEGER NOT NULL UNIQUE,
    detalhes TEXT NOT NULL);
CREATE TABLE cobranca (
    id TEXT PRIMARY KEY NOT NULL, aluno_id TEXT NOT NULL REFERENCES pessoa(id),
    responsavel_financeiro_id TEXT NOT NULL REFERENCES pessoa(id),
    descricao TEXT NOT NULL, vencimento TEXT NOT NULL,
    valor_centavos INTEGER NOT NULL CHECK(valor_centavos > 0),
    desconto_centavos INTEGER NOT NULL CHECK(desconto_centavos >= 0 AND desconto_centavos < valor_centavos),
    pagamento TEXT);

INSERT INTO turma (id, nome, valor, categoria, posicao) VALUES
    ('3263bac0-4501-47a2-8ec2-1206629987f0', 'Baby', 220, 'infantil', 0),
    ('b628a42e-0bd3-4ab8-a72a-7c06ba6609a6', 'Infantil', 220, 'infantil', 1),
    ('4d647203-436f-43c2-a54b-8432e8e965ec', 'Juvenil', 200, 'adulto', 2),
    ('14885127-97d6-401e-a8ac-8cc8b027dafd', 'Adulto', 200, 'adulto', 3),
    ('b51e6137-efa3-4a13-a929-b4ef7fdc68db', 'Dança do Ventre', 200, 'adulto', 4),
    ('95c094d8-7de5-4484-87c3-71282d793938', 'K-pop / Hip Hop', 200, 'adulto', 5);
