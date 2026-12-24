---
title: Pare-feu
description: Inspecter et contrôler le service de pare-feu ARGVUS.
---

ARGVUS Firewall décide quelles connexions venant d'autres ordinateurs atteignent celui-ci. La fenêtre, l'interface terminal et la ligne de commande utilisent les mêmes règles.

## Ouvrir

Ouvrez **ARGVUS Firewall** depuis le menu des applications, exécutez `argvus firewall` ou utilisez dans le Centre de contrôle Administration du système > Pare-feu > Ouvrir ARGVUS Firewall. Sans option, l'interface choisie dans Centre de contrôle > Apparence > Style des applications > Interfaces des applications > ARGVUS Firewall s'ouvre ; par défaut, c'est la fenêtre. Utilisez `--gui` ou `--tui` pour en forcer une. Sans affichage, l'interface terminal s'ouvre toujours.

## Pages

- **Vue d'ensemble** : l'interrupteur **Pare-feu**, **Démarrer avec le système**, le **Profil de protection** et **Autres connexions entrantes** (Bloquer ou Autoriser), qui s'applique lorsqu'aucune règle ne correspond.
- **Règles** : vos règles, lues de haut en bas. La première règle qui correspond décide.
- **En écoute** : programmes qui attendent des connexions et qui peut les joindre.
- **Blocages** : connexions refusées au cours des 24 dernières heures. Il faut activer **Journaliser les connexions bloquées** dans la page Avancé, et la page lit le journal système ; votre utilisateur doit donc avoir le droit de lire le journal système (par défaut, les groupes `wheel`, `adm` ou `systemd-journal`).
- **Avancé** : **Backend**, les options de protection, **Partager la connexion Internet**, **Interface préférée** et l'export et l'import de la configuration.

Les profils **Maison**, **Réseau public** et **Personnalisé** remplissent seulement les options de la page Avancé ; ils ne sont pas enregistrés.

Raccourcis : dans la fenêtre, Ctrl+1 à Ctrl+5 changent de page, Ctrl+N crée une règle, Ctrl+F recherche, Ctrl+S applique et F5 abandonne. Dans le terminal, les touches 1 à 5 changent de page, `n` crée une règle, `/` recherche, `a` applique, `u` abandonne et `?` affiche l'aide.

## Créer une règle

Pour autoriser le port 8080 uniquement pour le réseau local :

1. Ouvrez **Règles** et choisissez **Nouvelle règle**.
2. Réglez **Action** sur **Autoriser**.
3. Réglez **Protocole** sur TCP.
4. Saisissez `8080` dans **Ports**.
5. Sous **Qui peut accéder ?**, choisissez **Réseau local**.
6. Choisissez **Enregistrer la règle**, puis appliquez les modifications.

**Nom** est facultatif ; lorsqu'il est vide, les ports servent de nom. **Interface** est facultative, par exemple `eno1`, `wlan0` ou `virbr*`. Des préréglages de service, comme SSH ou Samba, remplissent les ports à votre place. Les ports acceptent des valeurs isolées et des plages, comme `80, 443, 5000-5010`. Sous **Qui peut accéder ?** figurent Tout le monde, Réseau local, Tout le monde (IPv4) et Seulement ces adresses, comme `192.168.0.0/24, 10.0.0.5`. Une règle s'applique à IPv4 et IPv6, sauf Tout le monde (IPv4), qui ne couvre que IPv4.

## Exemple : autoriser SSH uniquement sur le réseau local

1. Ouvrez **Règles** et choisissez **Nouvelle règle** (`Ctrl+N` dans la fenêtre, `n` dans le terminal).
2. Choisissez le service prêt à l'emploi **SSH**, qui remplit TCP et le port 22.
3. Dans **Action**, laissez **Autoriser**.
4. Dans **Qui peut accéder ?**, choisissez **Réseau local**.
5. Choisissez **Enregistrer la règle**, puis appliquez les modifications (`Ctrl+S` dans la fenêtre, `a` dans le terminal).
6. Depuis un autre ordinateur du réseau local, exécutez `ssh utilisateur@IP-de-cet-ordinateur`. Si la connexion fonctionne, choisissez **Garder** dans les 30 secondes.

Si SSH utilise un autre port, comme 2222, choisissez **Personnalisée** à la place du service, avec **Protocole** TCP et **Ports** `2222`, puis testez avec `ssh -p 2222`.

Pour n'accepter qu'un réseau, choisissez **Seulement ces adresses** et saisissez `192.168.0.0/24` dans **Adresses**.

## Appliquer les changements en toute sécurité

Les changements restent dans un brouillon jusqu'à leur application. Lorsque le pare-feu est actif, les nouvelles règles prennent effet immédiatement et vous avez 30 secondes pour les garder. Sans réponse, ou si le programme se ferme, les règles précédentes reviennent et le fichier de configuration n'est pas modifié. Le fichier n'est enregistré qu'après votre confirmation. Un changement qui renomme seulement une règle ou en désactive une ne demande pas de confirmation. Lorsque le pare-feu est arrêté, appliquer enregistre seulement le fichier.

## Choisir le backend

Dans **Avancé**, **Backend** choisit le programme qui charge les règles :

- **nftables** (recommandé) les garde dans sa propre table, `inet argvus_firewall`.
- **iptables**, pour la compatibilité, les garde dans des chaînes nommées `ARGVUS-*`.

Le changement déplace les règles vers l'autre backend. Les règles d'autres programmes, comme Docker, libvirt ou les VPN, ne sont pas modifiées. N'utilisez qu'un seul pare-feu : si ufw ou firewalld est actif, ARGVUS affiche un avertissement de conflit.

## Commandes

- `argvus firewall` ouvre l'interface préférée.
- `argvus firewall on [--yes]` active le pare-feu. Sans `--yes`, la commande demande de garder les règles.
- `argvus firewall off` le désactive.
- `argvus firewall status [--json]` affiche l'état, le backend et les avertissements.
- `argvus firewall rules` liste les règles dans l'ordre de lecture.
- `argvus firewall apply FICHIER [--yes]` charge un fichier de configuration et demande de le garder.
- `argvus firewall export` affiche la configuration.

Lorsque la question est posée dans un terminal, répondez `y` ou `yes` dans les 30 secondes. Sans terminal et sans `--yes`, les nouvelles règles sont annulées. Les changements demandent votre mot de passe via polkit ; la lecture de l'état ne le demande pas, dans une session locale active.

## Configuration et fichiers

- `/etc/argvus/firewall/firewall.toml` est la configuration enregistrée et la seule source des règles. Modifiez-la dans l'application, ou exportez une copie, modifiez-la, puis chargez-la avec `argvus firewall apply FICHIER`.
- `argvus-firewall.service` charge les règles enregistrées au démarrage, avant que le réseau ne soit actif. Seul son assistant, `/usr/lib/argvus-firewall/helper`, s'exécute en root, via polkit.
- `/var/lib/argvus-firewall/migration.json` conserve le rapport d'un import jusqu'à ce qu'il soit fermé.

## Mise à niveau depuis la version précédente

La version précédente (0.0.0) utilisait `config.conf` et `rules.fw`. Au premier démarrage ou enregistrement avec cette version, lorsqu'il n'existe pas de `firewall.toml`, ARGVUS importe `config.conf` et les lignes `iptables ... INPUT ... ACCEPT` et `DROP` reconnues dans `rules.fw`.

- Les lignes non reconnues figurent dans le rapport d'import et ne sont plus exécutées. Créez des règles équivalentes si vous en avez besoin.
- Les fichiers d'origine ne sont ni modifiés ni supprimés.
- Ce que l'ancienne version autorisait pour tout le monde devient une règle pour toute adresse IPv4.
- Les ports 80 et 443, que l'ancienne version laissait ouverts sans l'afficher, deviennent une règle visible. Supprimez-la si cet ordinateur n'est pas un serveur web.
- Les règles laissées par l'ancienne version sont remplacées lorsque vous activez le pare-feu.

## Dépannage

- **Accès coupé après application.** Ne gardez pas des règles qui vous bloquent : après 30 secondes, les règles précédentes reviennent. Si vous les avez gardées et perdu l'accès, ouvrez une session en local et exécutez `argvus firewall off`, ou utilisez l'interrupteur **Pare-feu**.
- **État « Modifié ».** Un autre programme a changé les règles. Désactivez puis réactivez le pare-feu pour les rétablir.
- **Conflit.** Un autre pare-feu est actif. Désactivez ufw ou firewalld pour qu'il n'en reste qu'un.
- **Docker.** Les ports publiés par Docker ne passent pas par ces règles. L'avertissement apparaît tant que l'interface `docker0` existe. Restreignez ces ports dans la configuration de Docker.
- **Page Blocages vide ou erreur d'accès.** Activez **Journaliser les connexions bloquées**, donnez à votre utilisateur le droit de lire le journal système (par défaut, les groupes `wheel`, `adm` ou `systemd-journal`), puis reconnectez-vous.
- **Tout est bloqué.** La configuration enregistrée n'a pas pu être lue, donc les règles par défaut sont utilisées. L'avertissement indique la cause ; corrigez ou enregistrez à nouveau le fichier.
