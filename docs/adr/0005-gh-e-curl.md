# 0005: GitHub pelo `gh` e rede pelo `curl`

**Contexto.** As configurações pedem uma conta do GitHub conectada e a busca de versões novas. Fazer isso dentro do Grimm exigiria registrar um OAuth App, guardar um token no cofre de cada sistema e trazer um cliente HTTP com TLS.

**Decisão.** Como na [0002](0002-git-pelo-executavel.md), chamar os programas do sistema. O `gh` faz o login pelo navegador e guarda a credencial; o Grimm só pergunta quem está conectado. O `curl` lê o endereço para onde `releases/latest` redireciona e baixa o instalador. A API do GitHub só é usada com a conta conectada, pelo `gh api`: sem login ela aceita 60 pedidos por hora por IP, e uma rede compartilhada esgota isso.

**Consequências.**

- O Grimm nunca tem um token em mãos. Proxy e certificados funcionam como no terminal.
- Conectar exige o `gh`, com `gh auth status --json`. Sem ele, o resto do Grimm funciona.
- A conexão é compartilhada com o `gh`: desconectar em um desconecta no outro.
- O `curl` vem no macOS e no Windows 10 ou mais novo; no Linux, o `.deb` o declara como dependência.
- Os nomes dos instaladores são os que o `cargo-packager` gera. Mudar o nome do produto ou do binário quebra a atualização de quem já instalou.
- Um app aberto pelo Finder não recebe o `PATH` do terminal, então as pastas do Homebrew entram no fim da busca.
