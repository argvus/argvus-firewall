---
title: Cortafuegos
description: Inspeccione y controle el servicio de firewall ARGVUS.
---

ARGVUS Firewall decide qué conexiones de otros equipos llegan a este. La ventana, la interfaz de terminal y la línea de comandos usan las mismas reglas.

## Abrirlo

Abra **ARGVUS Firewall** desde el menú de aplicaciones, ejecute `argvus firewall` o use en el Centro de Control Administración del sistema > Cortafuegos > Abrir ARGVUS Firewall. Sin opciones, se abre la interfaz elegida en Centro de Control > Apariencia > Estilo de aplicaciones > Interfaces de aplicaciones > ARGVUS Firewall; por defecto es la ventana. Use `--gui` o `--tui` para forzar una. Sin pantalla, siempre se abre la interfaz de terminal.

## Páginas

- **Resumen**: el interruptor **Firewall**, **Iniciar con el sistema**, el **Perfil de protección** y **Otras conexiones entrantes** (Bloquear o Permitir), que se aplica cuando ninguna regla coincide.
- **Reglas**: sus reglas, leídas de arriba abajo. Decide la primera regla que coincide.
- **A la escucha**: programas que esperan conexiones y quién puede alcanzarlos.
- **Bloqueos**: conexiones rechazadas en las últimas 24 horas. Requiere **Registrar conexiones bloqueadas** en la página Avanzado y lee el diario del sistema, así que su usuario debe tener permiso para leer el diario del sistema (por defecto, los grupos `wheel`, `adm` o `systemd-journal`).
- **Avanzado**: **Backend**, las opciones de protección, **Compartir la conexión a Internet**, **Interfaz preferida** y la exportación e importación de la configuración.

Los perfiles **Casa**, **Red pública** y **Personalizado** solo rellenan las opciones de Avanzado; no se guardan.

Atajos: en la ventana, Ctrl+1 a Ctrl+5 cambian de página, Ctrl+N crea una regla, Ctrl+F busca, Ctrl+S aplica y F5 descarta. En el terminal, las teclas 1 a 5 cambian de página, `n` crea una regla, `/` busca, `a` aplica, `u` descarta y `?` muestra la ayuda.

## Crear una regla

Para permitir el puerto 8080 solo para la red local:

1. Abra **Reglas** y elija **Nueva regla**.
2. Ponga **Acción** en **Permitir**.
3. Ponga **Protocolo** en TCP.
4. Escriba `8080` en **Puertos**.
5. En **¿Quién puede acceder?**, elija **Red local**.
6. Elija **Guardar regla** y después aplique los cambios.

**Nombre** es opcional; si está vacío, se usan los puertos como nombre. **Interfaz** es opcional, por ejemplo `eno1`, `wlan0` o `virbr*`. Los preajustes de servicio, como SSH o Samba, rellenan los puertos por usted. Los puertos admiten valores sueltos y rangos, como `80, 443, 5000-5010`. En **¿Quién puede acceder?** hay Cualquiera, Red local, Cualquiera (IPv4) y Solo estas direcciones, como `192.168.0.0/24, 10.0.0.5`. Una regla se aplica a IPv4 e IPv6, salvo Cualquiera (IPv4), que solo cubre IPv4.

## Ejemplo: permitir SSH solo en la red local

1. Abra **Reglas** y elija **Nueva regla** (`Ctrl+N` en la ventana, `n` en la terminal).
2. Elija el servicio predefinido **SSH**, que completa TCP y el puerto 22.
3. En **Acción**, deje **Permitir**.
4. En **¿Quién puede acceder?**, elija **Red local**.
5. Elija **Guardar regla** y aplique los cambios (`Ctrl+S` en la ventana, `a` en la terminal).
6. Desde otro equipo de la red local, ejecute `ssh usuario@IP-de-este-equipo`. Si la conexión funciona, elija **Conservar** en un plazo de 30 segundos.

Si SSH usa otro puerto, como 2222, elija **Personalizada** en lugar del servicio, con **Protocolo** TCP y **Puertos** `2222`, y pruebe con `ssh -p 2222`.

Para aceptar solo una red, elija **Solo estas direcciones** y escriba `192.168.0.0/24` en **Direcciones**.

## Aplicar cambios con seguridad

Los cambios quedan en un borrador hasta que los aplica. Con el cortafuegos encendido, las nuevas reglas entran en uso de inmediato y tiene 30 segundos para conservarlas. Sin respuesta, o si el programa se cierra, vuelven las reglas anteriores y el archivo de configuración no cambia. El archivo se guarda solo después de confirmar. Un cambio que solo renombra una regla o desactiva una no pide confirmación. Con el cortafuegos apagado, aplicar solo guarda el archivo.

## Elegir el backend

En **Avanzado**, **Backend** elige el programa que carga las reglas:

- **nftables** (recomendado) las mantiene en una tabla propia, `inet argvus_firewall`.
- **iptables**, por compatibilidad, las mantiene en cadenas llamadas `ARGVUS-*`.

Al cambiar, las reglas pasan al otro backend. Las reglas de otros programas, como Docker, libvirt o las VPN, no se modifican. Use un único cortafuegos: si ufw o firewalld están activos, ARGVUS muestra una advertencia de conflicto.

## Comandos

- `argvus firewall` abre la interfaz preferida.
- `argvus firewall on [--yes]` enciende el cortafuegos. Sin `--yes`, pregunta si se conservan las reglas.
- `argvus firewall off` lo apaga.
- `argvus firewall status [--json]` muestra el estado, el backend y las advertencias.
- `argvus firewall rules` lista las reglas en el orden en que se leen.
- `argvus firewall apply ARCHIVO [--yes]` carga un archivo de configuración y pregunta si se conserva.
- `argvus firewall export` imprime la configuración.

Cuando se pregunte en un terminal, responda `y` o `yes` en 30 segundos. Sin terminal y sin `--yes`, las nuevas reglas se revierten. Los cambios piden su contraseña mediante polkit; leer el estado no la pide, en una sesión local activa.

## Configuración y archivos

- `/etc/argvus/firewall/firewall.toml` es la configuración guardada y la única fuente de las reglas. Edítela desde la aplicación, o exporte una copia, edítela y cárguela con `argvus firewall apply ARCHIVO`.
- `argvus-firewall.service` carga las reglas guardadas al arrancar, antes de que la red esté activa. Solo su auxiliar, `/usr/lib/argvus-firewall/helper`, se ejecuta como root, mediante polkit.
- `/var/lib/argvus-firewall/migration.json` guarda el informe de una importación hasta que se descarte.

## Actualizar desde la versión anterior

La versión anterior (0.0.0) usaba `config.conf` y `rules.fw`. En el primer inicio o guardado con esta versión, cuando no existe `firewall.toml`, ARGVUS importa `config.conf` y las líneas `iptables ... INPUT ... ACCEPT` y `DROP` reconocidas de `rules.fw`.

- Las líneas no reconocidas aparecen en el informe de importación y ya no se ejecutan. Cree reglas equivalentes si las necesita.
- Los archivos originales no se modifican ni se borran.
- Lo que la versión antigua permitía a cualquiera pasa a ser una regla para cualquier dirección IPv4.
- Los puertos 80 y 443, que la versión antigua dejaba abiertos sin mostrarlo, pasan a ser una regla visible. Elimínela si este equipo no es un servidor web.
- Las reglas dejadas por la versión antigua se reemplazan al encender el cortafuegos.

## Solución de problemas

- **Sin acceso tras aplicar.** No conserve reglas que le bloqueen: tras 30 segundos vuelven las reglas anteriores. Si las conservó y perdió el acceso, inicie sesión en el equipo y ejecute `argvus firewall off`, o use el interruptor **Firewall**.
- **Estado "Modificado".** Otro programa cambió las reglas. Apague y encienda el cortafuegos para restaurarlas.
- **Conflicto.** Hay otro cortafuegos activo. Desactive ufw o firewalld para que quede solo uno.
- **Docker.** Los puertos publicados por Docker no pasan por estas reglas. La advertencia aparece mientras exista la interfaz `docker0`. Restrinja esos puertos en la configuración de Docker.
- **Página Bloqueos vacía o error de acceso.** Active **Registrar conexiones bloqueadas**, dé a su usuario permiso para leer el diario del sistema (por defecto, los grupos `wheel`, `adm` o `systemd-journal`) y vuelva a iniciar sesión.
- **Todo bloqueado.** No se pudo leer la configuración guardada, así que se usan las reglas por defecto. La advertencia indica el motivo; corrija o vuelva a guardar el archivo.
