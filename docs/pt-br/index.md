---
title: Firewall
description: Consulte e controle o firewall ARGVUS.
---

O ARGVUS Firewall decide quais conexões de outros computadores chegam a este. A janela, a interface de terminal e a linha de comando usam as mesmas regras.

## Abrir

Abra o **ARGVUS Firewall** pelo menu de aplicativos, execute `argvus firewall` ou use no Control Center a opção Administração do sistema > Firewall > Abrir o ARGVUS Firewall. Sem opção, abre a interface escolhida em Control Center > Aparência > Estilo do aplicativo > Interfaces de aplicativos > ARGVUS Firewall; o padrão é a janela. Use `--gui` ou `--tui` para forçar uma delas. Sem tela, a interface de terminal sempre é aberta.

## Páginas

- **Visão geral**: a chave **Firewall**, **Iniciar com o sistema**, o **Perfil de proteção** e **Outras conexões de entrada** (Bloquear ou Permitir), que vale quando nenhuma regra corresponde.
- **Regras**: suas regras, lidas de cima para baixo. A primeira regra que corresponde decide.
- **Em escuta**: programas que esperam conexões e quem pode alcançá-los.
- **Bloqueios**: conexões recusadas nas últimas 24 horas. Exige **Registrar conexões bloqueadas** na página Avançado e lê o diário do sistema, então seu usuário precisa ter permissão para ler o diário do sistema (por padrão, os grupos `wheel`, `adm` ou `systemd-journal`).
- **Avançado**: **Backend**, as opções de proteção, **Compartilhar a conexão com a Internet**, **Interface preferida** e a exportação e importação da configuração.

Os perfis **Casa**, **Rede pública** e **Personalizado** apenas preenchem as opções da página Avançado; eles não são salvos.

Atalhos: na janela, Ctrl+1 a Ctrl+5 mudam de página, Ctrl+N cria uma regra, Ctrl+F pesquisa, Ctrl+S aplica e F5 descarta. No terminal, as teclas 1 a 5 mudam de página, `n` cria uma regra, `/` pesquisa, `a` aplica, `u` descarta e `?` mostra a ajuda.

## Criar uma regra

Para permitir a porta 8080 somente para a rede local:

1. Abra **Regras** e escolha **Nova regra**.
2. Defina **Ação** como **Permitir**.
3. Defina **Protocolo** como TCP.
4. Digite `8080` em **Portas**.
5. Em **Quem pode acessar?**, escolha **Rede local**.
6. Escolha **Salvar regra** e depois aplique as alterações.

**Nome** é opcional; quando está vazio, as portas são usadas como nome. **Interface** é opcional, por exemplo `eno1`, `wlan0` ou `virbr*`. Predefinições de serviço, como SSH ou Samba, preenchem as portas para você. As portas aceitam valores isolados e intervalos, como `80, 443, 5000-5010`. Em **Quem pode acessar?** há Qualquer um, Rede local, Qualquer um (IPv4) e Somente estes endereços, como `192.168.0.0/24, 10.0.0.5`. Uma regra vale para IPv4 e IPv6, exceto Qualquer um (IPv4), que vale só para IPv4.

## Exemplo: liberar SSH só para a rede local

1. Abra **Regras** e escolha **Nova regra** (`Ctrl+N` na janela, `n` no terminal).
2. Escolha o serviço pronto **SSH**, que preenche TCP e a porta 22.
3. Em **Ação**, deixe **Permitir**.
4. Em **Quem pode acessar?**, escolha **Rede local**.
5. Escolha **Salvar regra** e aplique as alterações (`Ctrl+S` na janela, `a` no terminal).
6. De outro computador da rede local, execute `ssh usuario@IP-desta-máquina`. Se a conexão funcionar, escolha **Manter** em até 30 segundos.

Se o SSH usa outra porta, como 2222, escolha **Personalizada** no lugar do serviço, com **Protocolo** TCP e **Portas** `2222`, e teste com `ssh -p 2222`.

Para aceitar só uma rede, escolha **Somente estes endereços** e digite `192.168.0.0/24` em **Endereços**.

## Aplicar alterações com segurança

As alterações ficam em um rascunho até você aplicá-las. Com o firewall ligado, as novas regras entram em uso na hora e você tem 30 segundos para mantê-las. Sem resposta, ou se o programa for fechado, as regras anteriores voltam e o arquivo de configuração não muda. O arquivo só é salvo depois da sua confirmação. Uma alteração que apenas renomeia uma regra ou desativa uma não pede confirmação. Com o firewall desligado, aplicar apenas salva o arquivo.

## Escolher o backend

Em **Avançado**, **Backend** escolhe o programa que carrega as regras:

- **nftables** (recomendado) mantém as regras em uma tabela própria, `inet argvus_firewall`.
- **iptables**, por compatibilidade, mantém as regras em cadeias chamadas `ARGVUS-*`.

Ao trocar, as regras passam para o outro backend. Regras de outros programas, como Docker, libvirt ou VPNs, não são alteradas. Use apenas um firewall: se o ufw ou o firewalld estiver ativo, o ARGVUS mostra um aviso de conflito.

## Comandos

- `argvus firewall` abre a interface preferida.
- `argvus firewall on [--yes]` liga o firewall. Sem `--yes`, pergunta se as regras devem ser mantidas.
- `argvus firewall off` desliga o firewall.
- `argvus firewall status [--json]` mostra o estado, o backend e os avisos.
- `argvus firewall rules` lista as regras na ordem em que são lidas.
- `argvus firewall apply ARQUIVO [--yes]` carrega um arquivo de configuração e pergunta se deve mantê-lo.
- `argvus firewall export` imprime a configuração.

Quando perguntado em um terminal, responda `y` ou `yes` em até 30 segundos. Sem terminal e sem `--yes`, as novas regras são revertidas. Alterações pedem sua senha pelo polkit; a leitura do estado não pede, em uma sessão local ativa.

## Configuração e arquivos

- `/etc/argvus/firewall/firewall.toml` é a configuração salva e a única fonte das regras. Edite-a pelo aplicativo ou exporte uma cópia, edite-a e carregue-a com `argvus firewall apply ARQUIVO`.
- `argvus-firewall.service` carrega as regras salvas na inicialização, antes de a rede subir. Somente seu auxiliar, `/usr/lib/argvus-firewall/helper`, roda como root, pelo polkit.
- `/var/lib/argvus-firewall/migration.json` guarda o relatório de uma importação até que ele seja descartado.

## Atualização da versão anterior

A versão anterior (0.0.0) usava `config.conf` e `rules.fw`. Na primeira inicialização ou gravação com esta versão, quando não existe `firewall.toml`, o ARGVUS importa `config.conf` e as linhas `iptables ... INPUT ... ACCEPT` e `DROP` reconhecidas de `rules.fw`.

- Linhas não reconhecidas aparecem no relatório de importação e não são mais executadas. Crie regras equivalentes se precisar delas.
- Os arquivos originais não são alterados nem apagados.
- O que a versão antiga permitia para qualquer um passa a ser uma regra para qualquer endereço IPv4.
- As portas 80 e 443, que a versão antiga deixava abertas sem mostrar, passam a ser uma regra visível. Remova-a se este computador não for um servidor web.
- As regras deixadas pela versão antiga são substituídas quando você liga o firewall.

## Solução de problemas

- **Sem acesso após aplicar.** Não mantenha regras que bloqueiam você: após 30 segundos as regras anteriores voltam. Se você as manteve e perdeu o acesso, entre localmente e execute `argvus firewall off`, ou use a chave **Firewall**.
- **Estado "Alterado".** Outro programa alterou as regras. Desligue e ligue o firewall para restaurá-las.
- **Conflito.** Outro firewall está ativo. Desative o ufw ou o firewalld para que reste apenas um.
- **Docker.** Portas publicadas pelo Docker não passam por estas regras. O aviso aparece enquanto a interface `docker0` existir. Restrinja essas portas nas configurações do próprio Docker.
- **Página Bloqueios vazia ou erro de acesso.** Ative **Registrar conexões bloqueadas**, dê ao seu usuário permissão para ler o diário do sistema (por padrão, os grupos `wheel`, `adm` ou `systemd-journal`) e entre de novo.
- **Tudo bloqueado.** A configuração salva não pôde ser lida, então valem as regras padrão. O aviso informa o motivo; corrija ou salve o arquivo novamente.
