# Maison Lumière — Administração

Aplicação web local para a secretaria da Maison Lumière. Reúne agenda,
turmas, matrículas, professores, contas de cobrança e pagamentos com
comprovante. Usa FastAPI e PostgreSQL no backend e SvelteKit com
shadcn-svelte no frontend.

## Rodar

Com Docker Compose, GNU Make e `uv` instalados, inicie o Docker e rode
na raiz do projeto:

```sh
make up
```

Abra [http://127.0.0.1:3000](http://127.0.0.1:3000). Na primeira execução
o Compose cria o banco e aplica as migrações. `make down` para os serviços
sem apagar os dados.

- [Guia da aplicação](docs/versao-web.md): comandos, banco local e testes.
- [Backup diário do PostgreSQL](docs/versao-web.md#backup-diário-do-postgresql): onde ficam as cópias e como testar uma restauração.
- [Regras de negócio](docs/regras-de-negocio.md) e
  [especificações em revisão](docs/revisao/README.md).

O antigo aplicativo desktop está no [histórico do Git](https://github.com/caiobelfort/maisonadmin/tree/94243effbd1f6992b9efb739df499ec910dc3722).
A web não importa o `dados.sqlite3` do desktop. Preserve esse arquivo caso
precise consultar o histórico.
