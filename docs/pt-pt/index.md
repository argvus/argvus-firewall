---
title: Firewall
description: Consulte e controle o firewall ARGVUS.
---

O ARGVUS Firewall decide que ligações de outros computadores chegam a este. A janela, a interface de terminal e a linha de comandos usam as mesmas regras.

## Abrir

Abra o **ARGVUS Firewall** a partir do menu de aplicações, execute `argvus firewall` ou use no Control Center a opção Administração do sistema > Firewall > Abrir o ARGVUS Firewall. Sem opção, abre a interface escolhida em Control Center > Aspeto > Estilo da aplicação > Interfaces da aplicação > ARGVUS Firewall; o predefinido é a janela. Use `--gui` ou `--tui` para forçar uma delas. Sem ecrã, a interface de terminal abre sempre.

## Páginas

- **Visão geral**: o interruptor **Firewall**, **Iniciar com o sistema**, o **Perfil de proteção** e **Outras ligações de entrada** (Bloquear ou Permitir), que se aplica quando nenhuma regra corresponde.
- **Regras**: as suas regras, lidas de cima para baixo. A primeira regra que corresponde decide.
- **À escuta**: programas que esperam ligações e quem os pode alcançar.
- **Bloqueios**: ligações recusadas nas últimas 24 horas. Exige **Registar ligações bloqueadas** na página Avançado e lê o diário do sistema, pelo que o seu utilizador tem de ter permissão para ler o diário do sistema (por predefinição, os grupos `wheel`, `adm` ou `systemd-journal`).
- **Avançado**: **Backend**, as opções de proteção, **Partilhar a ligação à Internet**, **Interface preferida** e a exportação e importação da configuração.

Os perfis **Casa**, **Rede pública** e **Personalizado** apenas preenchem as opções da página Avançado; não são guardados.

Atalhos: na janela, Ctrl+1 a Ctrl+5 mudam de página, Ctrl+N cria uma regra, Ctrl+F pesquisa, Ctrl+S aplica e F5 descarta. No terminal, as teclas 1 a 5 mudam de página, `n` cria uma regra, `/` pesquisa, `a` aplica, `u` descarta e `?` mostra a ajuda.

## Criar uma regra

Para permitir a porta 8080 apenas para a rede local:

1. Abra **Regras** e escolha **Nova regra**.
2. Defina **Ação** como **Permitir**.
3. Defina **Protocolo** como TCP.
4. Introduza `8080` em **Portas**.
5. Em **Quem pode aceder?**, escolha **Rede local**.
6. Escolha **Guardar regra** e depois aplique as alterações.

**Nome** é opcional; quando está vazio, as portas são usadas como nome. **Interface** é opcional, por exemplo `eno1`, `wlan0` ou `virbr*`. Predefinições de serviço, como SSH ou Samba, preenchem as portas por si. As portas aceitam valores isolados e intervalos, como `80, 443, 5000-5010`. Em **Quem pode aceder?** há Qualquer um, Rede local, Qualquer um (IPv4) e Apenas estes endereços, como `192.168.0.0/24, 10.0.0.5`. Uma regra aplica-se a IPv4 e IPv6, exceto Qualquer um (IPv4), que se aplica só a IPv4.

## Exemplo: permitir SSH apenas na rede local

1. Abra **Regras** e escolha **Nova regra** (`Ctrl+N` na janela, `n` no terminal).
2. Escolha o serviço predefinido **SSH**, que preenche TCP e a porta 22.
3. Em **Ação**, deixe **Permitir**.
4. Em **Quem pode aceder?**, escolha **Rede local**.
5. Escolha **Guardar regra** e aplique as alterações (`Ctrl+S` na janela, `a` no terminal).
6. A partir de outro computador da rede local, execute `ssh utilizador@IP-deste-computador`. Se a ligação funcionar, escolha **Manter** em até 30 segundos.

Se o SSH usar outra porta, como 2222, escolha **Personalizada** em vez do serviço, com **Protocolo** TCP e **Portas** `2222`, e teste com `ssh -p 2222`.

Para aceitar apenas uma rede, escolha **Apenas estes endereços** e escreva `192.168.0.0/24` em **Endereços**.

## Aplicar alterações com segurança

As alterações ficam num rascunho até as aplicar. Com a firewall ligada, as novas regras entram em uso de imediato e tem 30 segundos para as manter. Sem resposta, ou se o programa for fechado, as regras anteriores voltam e o ficheiro de configuração não muda. O ficheiro só é guardado depois da sua confirmação. Uma alteração que apenas muda o nome de uma regra ou desativa uma não pede confirmação. Com a firewall desligada, aplicar apenas guarda o ficheiro.

## Escolher o backend

Em **Avançado**, **Backend** escolhe o programa que carrega as regras:

- **nftables** (recomendado) mantém as regras numa tabela própria, `inet argvus_firewall`.
- **iptables**, por compatibilidade, mantém as regras em cadeias com o nome `ARGVUS-*`.

Ao mudar, as regras passam para o outro backend. As regras de outros programas, como Docker, libvirt ou VPN, não são alteradas. Use apenas uma firewall: se o ufw ou o firewalld estiver ativo, o ARGVUS mostra um aviso de conflito.

## Comandos

- `argvus firewall` abre a interface preferida.
- `argvus firewall on [--yes]` liga a firewall. Sem `--yes`, pergunta se deve manter as regras.
- `argvus firewall off` desliga a firewall.
- `argvus firewall status [--json]` mostra o estado, o backend e os avisos.
- `argvus firewall rules` lista as regras na ordem em que são lidas.
- `argvus firewall apply FICHEIRO [--yes]` carrega um ficheiro de configuração e pergunta se o deve manter.
- `argvus firewall export` imprime a configuração.

Quando perguntado num terminal, responda `y` ou `yes` em 30 segundos. Sem terminal e sem `--yes`, as novas regras são revertidas. As alterações pedem a sua palavra-passe através do polkit; ler o estado não pede, numa sessão local ativa.

## Configuração e ficheiros

- `/etc/argvus/firewall/firewall.toml` é a configuração guardada e a única fonte das regras. Edite-a na aplicação ou exporte uma cópia, edite-a e carregue-a com `argvus firewall apply FICHEIRO`.
- `argvus-firewall.service` carrega as regras guardadas no arranque, antes de a rede estar ativa. Só o seu auxiliar, `/usr/lib/argvus-firewall/helper`, corre como root, através do polkit.
- `/var/lib/argvus-firewall/migration.json` guarda o relatório de uma importação até ser descartado.

## Atualização a partir da versão anterior

A versão anterior (0.0.0) usava `config.conf` e `rules.fw`. No primeiro arranque ou gravação com esta versão, quando não existe `firewall.toml`, o ARGVUS importa `config.conf` e as linhas `iptables ... INPUT ... ACCEPT` e `DROP` reconhecidas de `rules.fw`.

- As linhas não reconhecidas aparecem no relatório de importação e deixam de ser executadas. Crie regras equivalentes se precisar delas.
- Os ficheiros originais não são alterados nem apagados.
- O que a versão antiga permitia a qualquer um passa a ser uma regra para qualquer endereço IPv4.
- As portas 80 e 443, que a versão antiga deixava abertas sem o mostrar, passam a ser uma regra visível. Remova-a se este computador não for um servidor web.
- As regras deixadas pela versão antiga são substituídas quando liga a firewall.

## Resolução de problemas

- **Sem acesso após aplicar.** Não mantenha regras que o bloqueiam: após 30 segundos, as regras anteriores voltam. Se as manteve e perdeu o acesso, inicie sessão localmente e execute `argvus firewall off`, ou use o interruptor **Firewall**.
- **Estado "Alterada".** Outro programa alterou as regras. Desligue e volte a ligar a firewall para as restaurar.
- **Conflito.** Outra firewall está ativa. Desative o ufw ou o firewalld para que fique apenas uma.
- **Docker.** As portas publicadas pelo Docker não passam por estas regras. O aviso aparece enquanto existir a interface `docker0`. Restrinja essas portas nas definições do próprio Docker.
- **Página Bloqueios vazia ou erro de acesso.** Ative **Registar ligações bloqueadas**, dê ao seu utilizador permissão para ler o diário do sistema (por predefinição, os grupos `wheel`, `adm` ou `systemd-journal`) e inicie sessão de novo.
- **Tudo bloqueado.** A configuração guardada não pôde ser lida, pelo que se usam as regras predefinidas. O aviso indica o motivo; corrija ou guarde o ficheiro novamente.
