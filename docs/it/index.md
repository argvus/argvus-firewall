---
title: Firewall
description: Ispezionare e controllare il servizio firewall ARGVUS.
---

ARGVUS Firewall decide quali connessioni da altri computer raggiungono questo. La finestra, l'interfaccia da terminale e la riga di comando usano le stesse regole.

## Apertura

Apri **ARGVUS Firewall** dal menu delle applicazioni, esegui `argvus firewall` oppure usa nel Centro di Controllo Amministrazione del sistema > Firewall > Apri ARGVUS Firewall. Senza opzioni si apre l'interfaccia scelta in Centro di Controllo > Aspetto > Stile applicazioni > Interfacce applicazioni > ARGVUS Firewall; il predefinito è la finestra. Usa `--gui` o `--tui` per forzarne una. Senza schermo si apre sempre l'interfaccia da terminale.

## Pagine

- **Panoramica**: l'interruttore **Firewall**, **Avvia con il sistema**, il **Profilo di protezione** e **Altre connessioni in ingresso** (Blocca o Consenti), che vale quando nessuna regola corrisponde.
- **Regole**: le tue regole, lette dall'alto in basso. Decide la prima regola che corrisponde.
- **In ascolto**: programmi che attendono connessioni e chi può raggiungerli.
- **Blocchi**: connessioni rifiutate nelle ultime 24 ore. Richiede **Registra le connessioni bloccate** nella pagina Avanzate e legge il journal di sistema, quindi il tuo utente deve avere il permesso di leggere il journal di sistema (per impostazione predefinita, i gruppi `wheel`, `adm` o `systemd-journal`).
- **Avanzate**: **Backend**, le opzioni di protezione, **Condividi la connessione a Internet**, **Interfaccia preferita** e l'esportazione e importazione della configurazione.

I profili **Casa**, **Rete pubblica** e **Personalizzato** riempiono solo le opzioni della pagina Avanzate; non vengono salvati.

Scorciatoie: nella finestra, Ctrl+1 a Ctrl+5 cambiano pagina, Ctrl+N crea una regola, Ctrl+F cerca, Ctrl+S applica e F5 scarta. Nel terminale, i tasti da 1 a 5 cambiano pagina, `n` crea una regola, `/` cerca, `a` applica, `u` scarta e `?` mostra l'aiuto.

## Creare una regola

Per consentire la porta 8080 solo alla rete locale:

1. Apri **Regole** e scegli **Nuova regola**.
2. Imposta **Azione** su **Consenti**.
3. Imposta **Protocollo** su TCP.
4. Inserisci `8080` in **Porte**.
5. In **Chi può accedere?**, scegli **Rete locale**.
6. Scegli **Salva regola**, poi applica le modifiche.

**Nome** è facoltativo; se è vuoto, si usano le porte come nome. **Interfaccia** è facoltativa, per esempio `eno1`, `wlan0` o `virbr*`. I preset di servizio, come SSH o Samba, riempiono le porte al posto tuo. Le porte accettano valori singoli e intervalli, come `80, 443, 5000-5010`. In **Chi può accedere?** ci sono Chiunque, Rete locale, Chiunque (IPv4) e Solo questi indirizzi, come `192.168.0.0/24, 10.0.0.5`. Una regola vale per IPv4 e IPv6, tranne Chiunque (IPv4), che copre solo IPv4.

## Esempio: consentire SSH solo dalla rete locale

1. Apri **Regole** e scegli **Nuova regola** (`Ctrl+N` nella finestra, `n` nel terminale).
2. Scegli il servizio predefinito **SSH**, che imposta TCP e la porta 22.
3. In **Azione** lascia **Consenti**.
4. In **Chi può accedere?** scegli **Rete locale**.
5. Scegli **Salva regola** e applica le modifiche (`Ctrl+S` nella finestra, `a` nel terminale).
6. Da un altro computer della rete locale esegui `ssh utente@IP-di-questo-computer`. Se la connessione funziona, scegli **Mantieni** entro 30 secondi.

Se SSH usa un'altra porta, come 2222, scegli **Personalizzata** al posto del servizio, con **Protocollo** TCP e **Porte** `2222`, poi prova con `ssh -p 2222`.

Per accettare solo una rete, scegli **Solo questi indirizzi** e scrivi `192.168.0.0/24` in **Indirizzi**.

## Applicare le modifiche in sicurezza

Le modifiche restano in una bozza finché non le applichi. Con il firewall acceso, le nuove regole entrano subito in uso e hai 30 secondi per mantenerle. Senza risposta, o se il programma si chiude, tornano le regole precedenti e il file di configurazione non cambia. Il file viene salvato solo dopo la conferma. Una modifica che rinomina soltanto una regola o ne disattiva una non chiede conferma. Con il firewall spento, applicare si limita a salvare il file.

## Scegliere il backend

In **Avanzate**, **Backend** sceglie il programma che carica le regole:

- **nftables** (consigliato) le mantiene in una tabella propria, `inet argvus_firewall`.
- **iptables**, per compatibilità, le mantiene in catene chiamate `ARGVUS-*`.

Cambiando, le regole passano all'altro backend. Le regole di altri programmi, come Docker, libvirt o le VPN, non vengono modificate. Usa un solo firewall: se ufw o firewalld è attivo, ARGVUS mostra un avviso di conflitto.

## Comandi

- `argvus firewall` apre l'interfaccia preferita.
- `argvus firewall on [--yes]` accende il firewall. Senza `--yes`, chiede se mantenere le regole.
- `argvus firewall off` lo spegne.
- `argvus firewall status [--json]` mostra lo stato, il backend e gli avvisi.
- `argvus firewall rules` elenca le regole nell'ordine in cui vengono lette.
- `argvus firewall apply FILE [--yes]` carica un file di configurazione e chiede se mantenerlo.
- `argvus firewall export` stampa la configurazione.

Quando viene chiesto in un terminale, rispondi `y` o `yes` entro 30 secondi. Senza terminale e senza `--yes`, le nuove regole vengono annullate. Le modifiche chiedono la password tramite polkit; leggere lo stato non la chiede, in una sessione locale attiva.

## Configurazione e file

- `/etc/argvus/firewall/firewall.toml` è la configurazione salvata e l'unica fonte delle regole. Modificala dall'applicazione, oppure esporta una copia, modificala e caricala con `argvus firewall apply FILE`.
- `argvus-firewall.service` carica le regole salvate all'avvio, prima che la rete sia attiva. Solo il suo helper, `/usr/lib/argvus-firewall/helper`, viene eseguito come root, tramite polkit.
- `/var/lib/argvus-firewall/migration.json` conserva il rapporto di un'importazione finché non viene chiuso.

## Aggiornamento dalla versione precedente

La versione precedente (0.0.0) usava `config.conf` e `rules.fw`. Al primo avvio o salvataggio con questa versione, quando non esiste `firewall.toml`, ARGVUS importa `config.conf` e le righe `iptables ... INPUT ... ACCEPT` e `DROP` riconosciute in `rules.fw`.

- Le righe non riconosciute compaiono nel rapporto di importazione e non vengono più eseguite. Crea regole equivalenti se ti servono.
- I file originali non vengono modificati né cancellati.
- Ciò che la versione precedente consentiva a tutti diventa una regola per qualsiasi indirizzo IPv4.
- Le porte 80 e 443, che la versione precedente lasciava aperte senza mostrarlo, diventano una regola visibile. Rimuovila se questo computer non è un server web.
- Le regole lasciate dalla versione precedente vengono sostituite quando accendi il firewall.

## Risoluzione dei problemi

- **Fuori dal sistema dopo l'applicazione.** Non mantenere regole che ti bloccano: dopo 30 secondi tornano quelle precedenti. Se le hai mantenute e perso l'accesso, accedi localmente ed esegui `argvus firewall off`, oppure usa l'interruttore **Firewall**.
- **Stato "Modificato".** Un altro programma ha cambiato le regole. Spegni e riaccendi il firewall per ripristinarle.
- **Conflitto.** Un altro firewall è attivo. Disattiva ufw o firewalld in modo che ne resti uno solo.
- **Docker.** Le porte pubblicate da Docker non passano da queste regole. L'avviso compare finché esiste l'interfaccia `docker0`. Limita quelle porte nelle impostazioni di Docker.
- **Pagina Blocchi vuota o errore di accesso.** Attiva **Registra le connessioni bloccate**, concedi al tuo utente il permesso di leggere il journal di sistema (per impostazione predefinita, i gruppi `wheel`, `adm` o `systemd-journal`) e accedi di nuovo.
- **Tutto bloccato.** La configurazione salvata non è stata letta, quindi si usano le regole predefinite. L'avviso indica il motivo; correggi o salva di nuovo il file.
