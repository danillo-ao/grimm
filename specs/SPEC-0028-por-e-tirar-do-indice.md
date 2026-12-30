# SPEC-0028: Pôr e tirar do índice

| Campo | Valor |
|---|---|
| Status | Implementada |
| Contexto | Repository |
| Criada em | 2026-12-29 |
| Depende de | SPEC-0003, SPEC-0010, SPEC-0027 |
| Altera | SPEC-0002 (Alterações deixa de ser só leitura), SPEC-0027 (pôr e tirar do índice deixam de estar fora de escopo) |

## Objetivo

Escolher, na lista de alterações, o que entra no próximo commit, sem perder nenhuma versão de um arquivo por engano.

## Fora de escopo

Fazer commit, descartar mudanças da pasta, escolher só um trecho do arquivo, desfazer, e mudar a CLI.

## Regras

### Ações

- Na pasta e Não rastreados têm, em cada linha, o botão de pôr no índice. No índice tem o de tirar. A linha de uma pasta nova põe todos os arquivos dela.
- O título desses grupos tem a mesma ação para o grupo inteiro. Com texto na busca, ela vale só para os arquivos encontrados, e o botão diz isso.
- Pôr no índice um arquivo excluído da pasta põe a exclusão. Tirar um renomeado tira o nome novo e devolve o antigo.
- Tirar do índice nunca muda os arquivos da pasta.
- Arquivo em conflito não tem o botão: pôr no índice diria ao Git que o conflito foi resolvido, e isso é de Conflitos (SPEC-0003). Outro repositório dentro da pasta também não tem.

### Sem perder nada

- Quando a versão do índice não existe na pasta, a ação que a apagaria pede confirmação e diz o que se perde: tirar do índice um arquivo que também mudou na pasta, e pôr no índice a exclusão de um arquivo que ainda está lá.
- Pôr de novo um arquivo que mudou depois de entrar no índice não pede confirmação: é a rotina de atualizar o que vai no commit.
- A ação só vale para o arquivo que continua como a lista mostrou. O que mudou nesse meio tempo fica como está, e a lista se atualiza.

## Critérios de aceite

- **CA-01**: pôr e tirar funcionam para modificado, excluído, renomeado e não rastreado, com nome estranho e antes do primeiro commit, sem mudar os arquivos da pasta.
- **CA-02**: um arquivo em conflito e outro repositório nunca entram no índice por aqui.
- **CA-03**: o arquivo que mudou desde que a lista foi lida fica como está, e os outros mudam.
- **CA-04**: milhares de arquivos de uma vez funcionam.
- **CA-05**: só a ação que perde a versão do índice pede confirmação.
- **CA-06**: no desktop, o botão da linha, o da pasta nova e o do grupo movem os arquivos certos, e com texto na busca o do grupo só move os encontrados.
- **CA-07**: na menor janela, com um caminho longo, o botão não se sobrepõe a nada nem sai da caixa.
