# Maison Lumière — versão web local

A aplicação usa PostgreSQL local, FastAPI, SQLModel, Pydantic e Alembic
no backend, e SvelteKit com shadcn-svelte no frontend.

## Rodar localmente

Com Docker Compose v2 ou mais recente, GNU Make e `uv` instalados,
abra o Docker Desktop (ou inicie o daemon do Docker) e rode na raiz:

```sh
make up
```

Na primeira execução, o Make gera uma senha aleatória em `.env.local`
(ignorado pelo Git). O Compose cria o PostgreSQL, aplica as migrações do
Alembic e sobe o backend e o frontend. Abra `http://127.0.0.1:3000`.

| Comando | Ação |
| --- | --- |
| `make up` ou `make` | Constrói e sobe todos os serviços; aguarda ficarem saudáveis. |
| `make db` | Sobe apenas o PostgreSQL, sem aplicar as migrações da aplicação. |
| `make status` | Mostra o estado dos serviços. |
| `make logs` | Acompanha os logs. |
| `make down` | Para os serviços sem apagar os dados nem os backups. |

O banco `maison` usa o usuário `maison` e escuta em `127.0.0.1:5433`.
A senha está em `.env.local`; mantenha esse arquivo junto do ambiente local,
pois gerar outra senha não troca a senha já registrada no banco. O volume
`maison-admin_postgres_data` mantém os dados entre execuções. Para abrir
o `psql` sem copiar a senha:

```sh
docker compose --env-file .env.local exec db psql -U maison -d maison
```

Se houver conflito de portas, acrescente `MAISON_WEB_PORT` ou
`MAISON_POSTGRES_PORT` a `.env.local`. Para mudar o fuso horário usado pela
API, defina `MAISON_TIME_ZONE` (padrão: `America/Sao_Paulo`). Não exponha
os serviços na rede: o aplicativo não possui autenticação por operador nem TLS.

### Recuperar acesso ao banco se `.env.local` foi recriado

Se `make up` mostrar que o PostgreSQL está saudável, mas o backend não
subir, confira `docker compose --env-file .env.local logs backend`.
Se o erro for `password authentication failed for user "maison"`, o banco
pode ainda estar usando a senha do volume existente. Se você guardou o
`.env.local` original, restaure-o. Caso contrário, sincronize a senha do
usuário `maison` com a que foi gerada no novo `.env.local`, sem apagar os
dados:

```sh
make db
docker compose --env-file .env.local exec db psql -U maison -d postgres
```

No prompt do `psql`, digite `\password maison` e informe, duas vezes, apenas
o valor de `MAISON_POSTGRES_PASSWORD` do `.env.local`. A entrada não aparece
na tela. Saia com `\q` e execute `make up`. Se a variável
`MAISON_POSTGRES_PASSWORD` também foi definida no ambiente do terminal,
remova-a desse ambiente para que o Compose use `.env.local`.

## Backup do PostgreSQL a cada 6 horas

`make up` também sobe o serviço `db-backup`, após o backend aplicar as
migrações. Ele faz uma cópia no formato custom do `pg_dump` em cada janela de
6 horas (00h, 06h, 12h e 18h), no fuso de `MAISON_TIME_ZONE`. Se o Compose
estiver desligado no início de uma janela, faz a cópia ao subir, sem tentar
recriar as janelas perdidas. Falhas são registradas nos logs e o job tenta de
novo a cada minuto.

### Escolher a pasta dos backups

As cópias `maison-AAAA-MM-DD-HHh.dump` são gravadas na pasta definida por
`MAISON_BACKUP_DIR` em `.env.local`. Sem essa variável, ficam em `backups/`,
na raiz do projeto (ignorada pelo Git). No Windows, use barras normais:

```sh
MAISON_BACKUP_DIR=C:/Users/fulano/Documents/Backups Maison
```

Depois de alterar a pasta, execute `make up` de novo. A pasta é criada se
não existir. No Linux, ela precisa permitir gravação pelo UID 70, o usuário
`postgres` da imagem.

Após um novo backup bem-sucedido, o job remove da pasta as cópias com pelo
menos 30 dias. `make down` e `docker compose down --volumes` preservam as
cópias, pois elas ficam fora dos volumes do Docker.

### Guardar uma cópia fora do computador

As cópias contêm dados pessoais e comprovantes. Para se recuperar de uma perda
do computador, mantenha a pasta sincronizada com um armazenamento protegido.
Com o Google Drive para computador, escolha uma pasta local (por exemplo, em
`Documentos`) e adicione-a em **Preferências > Meu computador > Adicionar
pasta**. Evite apontar `MAISON_BACKUP_DIR` para a unidade virtual do Drive
(`G:`), que pode não ficar acessível ao Docker. Remoções feitas pelo job são
sincronizadas e vão para a lixeira do Drive.

### Testar uma restauração

Com o Compose em execução, crie uma base separada e substitua o nome pela cópia
desejada. Os comandos não alteram a base `maison` usada pela aplicação.

```sh
docker compose --env-file .env.local logs db-backup
docker compose --env-file .env.local exec db-backup ls -l /backups
docker compose --env-file .env.local exec db createdb -U maison maison_restaurado
docker compose --env-file .env.local exec db-backup pg_restore   --single-transaction --dbname=maison_restaurado /backups/maison-AAAA-MM-DD-HHh.dump
```

No Git Bash, prefixe os comandos que usam `/backups` com `MSYS_NO_PATHCONV=1`
para que o caminho não seja convertido para um caminho do Windows.

## Desenvolvimento sem Compose

Para rodar com recarga local e SQLite, use `uv` com Python 3.12 e
Node.js 22.17 ou mais recente. Partindo da raiz, abra dois terminais:

```sh
cd backend
uv sync --locked
uv run --locked alembic upgrade head
uv run --locked uvicorn maison.main:app --host 127.0.0.1 --port 8000 --reload
```

```sh
cd frontend
npm ci
npm run dev
```

Abra `http://127.0.0.1:5173`. A Agenda abre no dia atual e oferece o
cadastro da primeira turma se a grade estiver vazia.

Para usar o frontend compilado, execute `npm run build` e `npm start`
em `frontend/`. Acesse `http://127.0.0.1:3000` e mantenha o backend
em execução. Use `PORT` para mudar a porta do frontend compilado ou
`MAISON_API_URL` para apontá-lo para outra porta **local** do backend.
Não exponha os serviços na rede: o aplicativo não possui autenticação
por operador nem TLS.

Sem `MAISON_DATABASE_URL`, o backend usa `backend/maison.sqlite3`. Para
usar o PostgreSQL de `make db` com a API fora do Compose, forneça
`postgresql+psycopg://maison:<senha>@127.0.0.1:5433/maison` nessa variável
antes de rodar o Alembic e o Uvicorn. O Alembic cria e atualiza o esquema;
não transfere dados do SQLite para o PostgreSQL.

**A aplicação não abre nem importa o `dados.sqlite3` do antigo desktop.**
Se você usou aquela versão, preserve uma cópia do banco para consulta
histórica. Não use o arquivo original como destino do Alembic.

## Fluxos e limites

| Área | Comportamento |
| --- | --- |
| Agenda | Grade diária, workshops e janelas de particulares separadas. Grades completas que ocupam a sala não podem se sobrepor. Os totais financeiros não mudam ao navegar no calendário. |
| Turmas e planos | Tipo, categoria, preço, grade, professor opcional e ciclo letivo com virada de 1 a 28. Turmas com inscrições não são excluídas. |
| Matrículas e alunos | Criação ou reuso de matrícula, validação de responsável adulto para menores, aprovação manual, cancelamento regular sem apagar a matrícula, busca, filtro e CSV das inscrições ativas. Alunos aparecem uma vez na lista mesmo em várias turmas. |
| Workshops | Taxa de matrícula dispensada no primeiro ingresso, cobrança gerada com vencimento, competência e desconto manual. |
| Particulares | Calcula o valor pelos dias contratados; não reserva datas nem gera cobrança. |
| Pessoas e professores | Edição de dados de contato e cadastro de professor novo ou a partir de pessoa existente. |
| Contas de cobrança | Um titular por conta, conta reutilizável por vários alunos, troca de vínculo e titular sem reatribuir cobranças já emitidas. |
| Cobranças e pagamentos | Baixa com revisão e comprovante de até 5 MiB. Correção só entre cobranças do mesmo titular na emissão e mesmo valor líquido, preservando data, comprovante e trilha de correções. |
| Mensagens e configurações | Lembretes editáveis para copiar e enviar à mão; configuração do preço fixo da experimental. |

Esta versão não gera taxa de matrícula nem mensalidades, não oferece
lançamento avulso ou fluxo de aula experimental e não automatiza emissão
fiscal ou WhatsApp. Novos cadastros de turmas exigem grade completa.
Veja as [regras em revisão](revisao/README.md) para o escopo ainda pendente.

## Organização e verificações

- `backend/maison/domain.py` reúne funções sem I/O para regras como idade,
  conflitos de horário, ciclo letivo e situação da cobrança.
- `schemas.py` valida as entradas. `workflows.py` recebe uma sessão
  explícita e aplica as regras em transações. `views.py` monta as
  projeções de leitura, sem carregar o binário dos comprovantes nas listas.
- O browser usa `/api` da própria origem. O servidor SvelteKit repassa as
  chamadas à API local sem habilitar CORS e limita o tamanho do envio.

```sh
# em backend/
uv run --locked ruff check
uv run --locked ruff format --check
uv run --locked python -m pytest
uv run --locked alembic check  # com a base já migrada

# em frontend/
npm run check
npm run build
```

Os testes usam SQLite por padrão. Defina `MAISON_TEST_DATABASE_URL` com uma
URL PostgreSQL para rodar a mesma suíte nesse banco: cada teste cria e remove
seu próprio esquema, sem tocar nas tabelas da aplicação. O usuário de teste
precisa ter permissão para criar esquemas.
