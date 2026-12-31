# Auditoría de cobertura de Reset Alerts



## Fuentes activas verificadas en la configuración del servicio



| Fuente | Consulta | Cobertura |

| --- | --- | --- |

| https://status.openai.com/history.rss | 300 s | Incidentes de OpenAI |

| https://status.claude.com/history.rss | 300 s | Incidentes de Claude |

| https://developers.openai.com/rss.xml | 300 s | Noticias oficiales para desarrolladores |



El foro https://community.openai.com/c/codex/37.json está desactivado.

Exige IDs de autores verificados. El cliente Windows puede activar por separado

las API de incidentes https://status.openai.com/api/v2/incidents.json y

https://status.claude.com/api/v2/incidents.json y consulta ntfy cada 300 s

cuando está habilitado. Los ajustes locales determinan qué canales están activos.



La espera de un sondeo es de 0 a aproximadamente 300 s por etapa, más

red y procesamiento. Para el camino servicio → ntfy → Windows pueden acumularse

unos 600 s en condiciones normales. El servicio duerme después del trabajo,

por lo que los fallos y tiempos de respuesta pueden ampliar la espera.

No existe garantía de entrega anticipada ni de latencia máxima.



## Contraste histórico



- Codex, noviembre de 2026. La [ayuda oficial](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan)

  documenta retrospectivamente el reset guardado del 24 de noviembre para

  Business. La [respuesta de OpenAI Support](https://community.openai.com/t/official-weekly-reset-announcements/1379194)

  explica que los anuncios en X son puntuales y carecen de un lugar único.

  La fuente no está monitorizada y no se verificó un anuncio previo original

  de ese evento. No hay evidencia de detección anticipada.

- Claude, 21 de diciembre. El [anuncio oficial](https://www.anthropic.com/claude-opus-5-6-and-sonnet-5-6)

  describe un reset guardado para usuarios elegibles y un aumento temporal.

  Es una página web que no se consulta directamente. No se verificó que el

  RSS incluyera ese texto antes de su aplicación.

- Claude, 23 de abril. El [informe oficial](https://www.anthropic.com/research/april-23-postmortem)

  anunció un reset para suscriptores ese mismo día. No aporta una hora futura

  verificable en el pasaje del anuncio.



La reproducción local del clasificador con textos representativos de los

anuncios de Claude produjo `review` en ambos casos. El anuncio de reset

guardado usa una formulación que el clasificador no reconoce y el segundo

describe una acción en curso. Ninguno demuestra detección anticipada.

No se dispone de una captura temporal del RSS que pruebe su presencia histórica.



## Servicio y seguridad



Se verificó el contenedor LXC de destino. systemd mantiene

quotahub-reset.service habilitado y activo. Usa Python 3.14 y biblioteca estándar,

SQLite, DynamicUser y credenciales de systemd. Reinicia tras fallo con 15 s de

espera. No usa Docker. La inspección mostró cero reinicios desde el último inicio.

La unidad conserva datos en StateDirectory y lee la configuración privada

mediante LoadCredential.



Los temas de ntfy.sh configurados son nombres aleatorios secretos.

No hay autenticación de publicador ni suscriptor en esta configuración.

Quien obtenga el nombre puede leer o publicar. HTTPS protege el transporte.

Para autenticación real se requiere un servidor ntfy con usuarios, ACL y

credenciales separadas. El cliente Windows actual limita el relay a ntfy.sh.

No enviar datos privados ni tokens en mensajes.



No se encontró integración Discord en el código de QuotaHub. No se inspeccionó

el contenido de servidores o canales privados de Discord. Los webhooks pueden

servir para entregar avisos a un canal autorizado, sin proporcionar acceso

general a mensajes de otros servidores. Evitar automatización de cuentas

personales y no compartir URLs de webhooks. Las fuentes sociales requieren

verificar autoría y acceso legítimo.



## Prueba Samsung con el PC apagado



1. Instala ntfy desde su distribución oficial y permite notificaciones.

2. En la instalación privada, abre el archivo local de suscripciones indicado

   por QuotaHub y añade cada tema en ntfy. No compartas sus nombres.

3. En Android, abre los ajustes de notificaciones de ntfy y asigna sonidos

   por canal o prioridad disponible. Activa entrega instantánea si aparece.

4. En Ajustes > Aplicaciones > ntfy > Batería, permite actividad en segundo

   plano y selecciona Sin restricciones si la entrega se retrasa. Revisa las

   aplicaciones en suspensión de Samsung.

5. Con el teléfono bloqueado, envía una prueba desde la función de prueba de

   ntfy. Para verificar el recorrido completo, el administrador del servicio

   puede enviar un mensaje de prueba al tema desde el contenedor. Apaga el PC

   y repite desde el contenedor por otro dispositivo. Confirma hora y sonido.



Ver [documentación ntfy para Android](https://docs.ntfy.sh/subscribe/phone/).



## Windows y distribución



Las acciones de prueba 204 y 205 llaman al mismo código de notificación y

sonido que los avisos reales. El intento automatizado de localizar la ventana

de bandeja desde la sesión de herramientas falló. No se verificó la

visualización ni la reproducción física. Ejecutar ambos botones de prueba

desde Ajustes > Reset Alerts.



Se retiraron referencias de infraestructura privada de la documentación

pública. El empaquetador copia una lista explícita de archivos del servicio.

Los archivos locales de temas, configuración y bases de datos no forman

parte de esa lista. No se ha publicado ningún paquete.



## Alternativas verificadas



[Discord Webhooks](https://docs.discord.com/developers/resources/webhook)

permite entregar mensajes a un canal autorizado. `wait=true` solicita

confirmación del mensaje. Un webhook entrante no monitoriza otros canales.

Un bot autorizado requiere permisos y, para ciertos contenidos, intents.

No se configuró ningún webhook ni se enviaron mensajes a Discord.



[ntfy](https://docs.ntfy.sh/config/) documenta que ntfy.sh permite lectura y

escritura anónimas. Una instancia propia admite `auth-default-access: deny-all`,

usuarios, tokens y ACL por tema. El cliente actual requiere adaptar su lista

de hosts para admitir una instancia autenticada. Las [notificaciones Android](https://docs.ntfy.sh/subscribe/phone/)

dependen de permisos, prioridad y restricciones de batería.


## Seguimiento de fuentes adicionales

El servicio admite un espejo comunitario del hilo
https://community.openai.com/t/28-days-of-shipping-at-openai/1403897
consultado cada 60 segundos. El hilo enlaza publicaciones de
https://x.com/thsottiaux y su autor indica que se actualiza automáticamente.
El espejo es comunitario. Los avisos se etiquetan como indicios sin confirmar
y enlazan el original en X. Se valida el ID del autor del hilo y la ruta del
enlace. La primera consulta establece la referencia sin enviar avisos antiguos.
No se garantiza que el autor siga actualizándolo ni que X sea accesible.
La muestra real contenía 13 enlaces candidatos históricos. No se demostró
una detección anterior a la aplicación de un reset.

Los RSS oficiales mantienen su intervalo de 300 segundos. La consulta del
espejo añade hasta aproximadamente 60 segundos desde su actualización, además
del retraso del propio espejo y de la red. Windows sigue consultando ntfy cada
300 segundos. Android depende de ntfy y sus ajustes de entrega.

Los anuncios de Claude en blogs oficiales, por ejemplo
https://www.anthropic.com/claude-opus-5-6-and-sonnet-5-6, pueden aparecer
fuera de los RSS de estado. No se verificó un feed gratuito completo de
anuncios de cuota de Anthropic. No se incorporó un endpoint supuesto.
X requiere acceso verificable para monitorización directa. El foro de OpenAI
ofrece enlaces públicos, con cobertura parcial. Discord requiere acceso
autorizado y permisos de bot para leer canales. La inspección del nodo y
contenedor no identificó un servicio Discord de alertas reutilizable.

## Evaluación ntfy privado

Tailscale está activo en el contenedor inspeccionado. Tailscale Serve puede
proporcionar HTTPS dentro de la red privada, sujeto a las políticas del
tailnet. https://tailscale.com/docs/features/tailscale-serve
ntfy admite usuarios, tokens y ACL con acceso predeterminado deny-all.
https://docs.ntfy.sh/config/
No se desplegó una instancia nueva. El cliente Windows actual limita el host
a ntfy.sh y necesita cambios para admitir una instancia autenticada.
El servicio público actual usa nombres secretos y no autentica al emisor.
Una instancia propia puede requerir entrega instantánea en Android y mantener
una conexión, con efecto sobre la batería.

## Prueba Samsung

Suscribe ntfy a los dos temas privados ya configurados, usando el archivo local
de suscripciones. Permite notificaciones y actividad en segundo plano.
En Samsung revisa Ajustes > Aplicaciones > ntfy > Batería y las aplicaciones
en suspensión. Activa entrega instantánea si es necesario y asigna sonidos
en los ajustes de canales de notificación disponibles.

Apaga el PC y bloquea el teléfono. Desde otro dispositivo con acceso SSH al
contenedor, el administrador puede publicar un mensaje de prueba en cada tema
leyendo los nombres desde la configuración privada. Comprueba hora y sonido
en ambos avisos. En esta validación el servidor ntfy aceptó ambos mensajes
de prueba con HTTP 200. La recepción física queda pendiente.
