---
title: Firewall
description: Überprüfen und steuern Sie den ARGVUS-Firewall-Dienst.
---

ARGVUS Firewall bestimmt, welche Verbindungen von anderen Computern dieses Gerät erreichen. Das Fenster, die Terminal-Oberfläche und die Kommandozeile verwenden dieselben Regeln.

## Öffnen

Öffnen Sie **ARGVUS Firewall** über das Anwendungsmenü, führen Sie `argvus firewall` aus oder nutzen Sie im Kontrollzentrum Systemverwaltung > Firewall > ARGVUS Firewall öffnen. Ohne Option öffnet sich die Oberfläche, die unter Kontrollzentrum > Darstellung > Anwendungsstil > Anwendungsoberflächen > ARGVUS Firewall gewählt ist; Standard ist das Fenster. Mit `--gui` oder `--tui` erzwingen Sie eine Oberfläche. Ohne Anzeige öffnet sich immer die Terminal-Oberfläche.

## Seiten

- **Übersicht**: der Schalter **Firewall**, **Mit dem System starten**, das **Schutzprofil** und **Andere eingehende Verbindungen** (Blockieren oder Erlauben), das gilt, wenn keine Regel passt.
- **Regeln**: Ihre Regeln, von oben nach unten gelesen. Die erste passende Regel entscheidet.
- **Lauschend**: Programme, die auf Verbindungen warten, und wer sie erreichen kann.
- **Blockiert**: Verbindungen, die in den letzten 24 Stunden abgelehnt wurden. Dafür muss **Blockierte Verbindungen protokollieren** auf der Seite Erweitert aktiv sein. Die Seite liest das Systemjournal, daher muss Ihr Benutzer das Systemjournal lesen dürfen (standardmäßig die Gruppen `wheel`, `adm` oder `systemd-journal`).
- **Erweitert**: **Backend**, die Schutzoptionen, **Internetverbindung teilen**, **Bevorzugte Oberfläche** sowie Export und Import der Konfiguration.

Die Profile **Zuhause**, **Öffentliches Netzwerk** und **Angepasst** füllen nur die Optionen der Seite Erweitert; sie werden nicht gespeichert.

Tastenkürzel: Im Fenster wechseln Strg+1 bis Strg+5 die Seite, Strg+N erstellt eine Regel, Strg+F sucht, Strg+S wendet an und F5 verwirft. Im Terminal wechseln die Tasten 1 bis 5 die Seite, `n` erstellt eine Regel, `/` sucht, `a` wendet an, `u` verwirft und `?` zeigt die Hilfe.

## Eine Regel erstellen

Um Port 8080 nur für das lokale Netzwerk zu erlauben:

1. Öffnen Sie **Regeln** und wählen Sie **Neue Regel**.
2. Setzen Sie **Aktion** auf **Erlauben**.
3. Setzen Sie **Protokoll** auf TCP.
4. Geben Sie `8080` bei **Ports** ein.
5. Wählen Sie unter **Wer darf zugreifen?** die Option **Lokales Netzwerk**.
6. Wählen Sie **Regel speichern** und wenden Sie dann die Änderungen an.

**Name** ist optional; ist er leer, werden die Ports als Name verwendet. **Schnittstelle** ist optional, zum Beispiel `eno1`, `wlan0` oder `virbr*`. Dienstvorlagen wie SSH oder Samba füllen die Ports für Sie aus. Ports akzeptieren einzelne Werte und Bereiche, wie `80, 443, 5000-5010`. Bei **Wer darf zugreifen?** stehen Alle, Lokales Netzwerk, Alle (IPv4) und Nur diese Adressen zur Auswahl, etwa `192.168.0.0/24, 10.0.0.5`. Eine Regel gilt für IPv4 und IPv6, außer Alle (IPv4), das nur IPv4 abdeckt.

## Beispiel: SSH nur für das lokale Netzwerk erlauben

1. Öffnen Sie **Regeln** und wählen Sie **Neue Regel** (`Strg+N` im Fenster, `n` im Terminal).
2. Wählen Sie den fertigen Dienst **SSH**, der TCP und Port 22 einträgt.
3. Lassen Sie unter **Aktion** den Wert **Erlauben**.
4. Stellen Sie unter **Wer darf zugreifen?** den Wert **Lokales Netzwerk** ein.
5. Wählen Sie **Regel speichern** und wenden Sie die Änderungen an (`Strg+S` im Fenster, `a` im Terminal).
6. Führen Sie von einem anderen Computer im lokalen Netzwerk `ssh benutzer@IP-dieses-Computers` aus. Wenn die Verbindung klappt, wählen Sie innerhalb von 30 Sekunden **Behalten**.

Wenn SSH einen anderen Port nutzt, etwa 2222, wählen Sie statt des Dienstes **Eigene**, mit **Protokoll** TCP und **Ports** `2222`, und testen Sie mit `ssh -p 2222`.

Um nur ein Netz zuzulassen, wählen Sie **Nur diese Adressen** und tragen unter **Adressen** `192.168.0.0/24` ein.

## Änderungen sicher anwenden

Änderungen bleiben im Entwurf, bis Sie sie anwenden. Ist die Firewall eingeschaltet, wirken die neuen Regeln sofort und Sie haben 30 Sekunden, um sie zu behalten. Ohne Antwort oder wenn das Programm geschlossen wird, kehren die vorherigen Regeln zurück und die Konfigurationsdatei bleibt unverändert. Die Datei wird erst nach Ihrer Bestätigung gespeichert. Eine Änderung, die nur einen Namen umbenennt oder eine Regel deaktiviert, fragt nicht nach. Ist die Firewall ausgeschaltet, speichert das Anwenden nur die Datei.

## Backend wählen

Unter **Erweitert** wählt **Backend** das Programm, das die Regeln lädt:

- **nftables** (empfohlen) hält sie in einer eigenen Tabelle, `inet argvus_firewall`.
- **iptables** hält sie aus Kompatibilitätsgründen in Ketten mit dem Namen `ARGVUS-*`.

Beim Wechsel werden die Regeln in das andere Backend übernommen. Regeln anderer Programme, wie Docker, libvirt oder VPNs, bleiben unverändert. Verwenden Sie nur eine Firewall: Ist ufw oder firewalld aktiv, zeigt ARGVUS eine Konfliktwarnung.

## Befehle

- `argvus firewall` öffnet die bevorzugte Oberfläche.
- `argvus firewall on [--yes]` schaltet die Firewall ein. Ohne `--yes` fragt der Befehl, ob die Regeln behalten werden sollen.
- `argvus firewall off` schaltet sie aus.
- `argvus firewall status [--json]` zeigt den Zustand, das Backend und die Warnungen.
- `argvus firewall rules` listet die Regeln in der Reihenfolge, in der sie gelesen werden.
- `argvus firewall apply DATEI [--yes]` lädt eine Konfigurationsdatei und fragt, ob sie behalten werden soll.
- `argvus firewall export` gibt die Konfiguration aus.

Bei der Abfrage im Terminal antworten Sie innerhalb von 30 Sekunden mit `y` oder `yes`. Ohne Terminal und ohne `--yes` werden die neuen Regeln zurückgesetzt. Änderungen fragen über polkit nach Ihrem Passwort; das Lesen des Zustands in einer aktiven lokalen Sitzung nicht.

## Konfiguration und Dateien

- `/etc/argvus/firewall/firewall.toml` ist die gespeicherte Konfiguration und die einzige Quelle der Regeln. Bearbeiten Sie sie in der Anwendung oder exportieren Sie eine Kopie, bearbeiten Sie sie und laden Sie sie mit `argvus firewall apply DATEI`.
- `argvus-firewall.service` lädt die gespeicherten Regeln beim Start, bevor das Netzwerk aktiv ist. Nur sein Helfer, `/usr/lib/argvus-firewall/helper`, läuft als root, über polkit.
- `/var/lib/argvus-firewall/migration.json` enthält den Bericht eines Imports, bis er verworfen wird.

## Aktualisierung von der vorherigen Version

Die vorherige Version (0.0.0) nutzte `config.conf` und `rules.fw`. Beim ersten Start oder Speichern mit dieser Version importiert ARGVUS, wenn keine `firewall.toml` existiert, `config.conf` und die erkannten Zeilen `iptables ... INPUT ... ACCEPT` und `DROP` aus `rules.fw`.

- Nicht erkannte Zeilen stehen im Importbericht und werden nicht mehr ausgeführt. Erstellen Sie bei Bedarf gleichwertige Regeln.
- Die Originaldateien werden nicht geändert oder gelöscht.
- Was die alte Version für alle erlaubte, wird eine Regel für jede IPv4-Adresse.
- Die Ports 80 und 443, die die alte Version ohne Hinweis offen ließ, werden zu einer sichtbaren Regel. Entfernen Sie sie, wenn dieser Computer kein Webserver ist.
- Regeln der alten Version werden ersetzt, wenn Sie die Firewall einschalten.

## Fehlerbehebung

- **Ausgesperrt nach dem Anwenden.** Behalten Sie keine Regeln, die Sie blockieren: Nach 30 Sekunden kehren die vorherigen Regeln zurück. Haben Sie sie behalten und keinen Zugriff mehr, melden Sie sich lokal an und führen Sie `argvus firewall off` aus oder nutzen Sie den Schalter **Firewall**.
- **Zustand „Geändert“.** Ein anderes Programm hat die Regeln geändert. Schalten Sie die Firewall aus und wieder ein, um sie herzustellen.
- **Konflikt.** Eine andere Firewall ist aktiv. Deaktivieren Sie ufw oder firewalld, sodass nur eine übrig bleibt.
- **Docker.** Von Docker veröffentlichte Ports laufen nicht über diese Regeln. Die Warnung erscheint, solange die Schnittstelle `docker0` existiert. Beschränken Sie diese Ports in den eigenen Einstellungen von Docker.
- **Leere Seite Blockiert oder Zugriffsfehler.** Aktivieren Sie **Blockierte Verbindungen protokollieren**, erlauben Sie Ihrem Benutzer, das Systemjournal zu lesen (standardmäßig die Gruppen `wheel`, `adm` oder `systemd-journal`), und melden Sie sich erneut an.
- **Alles ist blockiert.** Die gespeicherte Konfiguration konnte nicht gelesen werden, daher gelten die Standardregeln. Die Warnung nennt den Grund; korrigieren oder speichern Sie die Datei erneut.
