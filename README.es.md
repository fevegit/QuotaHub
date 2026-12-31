<p align="center"><img src="res/quotahub.png" width="96" alt="Icono de QuotaHub"></p>

<h1 align="center">QuotaHub</h1>

<p align="center"><strong>Your AI limits. At a glance.</strong><br>Tus límites de IA, de un vistazo.<br>Monitor gratuito y de código abierto de cuotas de Codex y Claude para Windows.</p>

<p align="center"><a href="README.md">English</a> · GPL-3.0-or-later</p>

<p align="center"><img src="res/publication-taskbar-candidates.png" width="520" alt="Captura real de la barra de tareas de Windows 11 con BatteryHub y QuotaHub en ejecución"></p>

## Acerca del proyecto

Uso OpenAI Codex y Claude Code con frecuencia y quería consultar mis límites de uso sin abrir otra ventana. Inspirado por BatteryHub, adapté parte de su renderizado e integración con la barra de tareas para crear un monitor compacto de cuotas. OpenAI Codex se utilizó como asistente de desarrollo.

QuotaHub es un proyecto comunitario independiente. No es un producto oficial de OpenAI ni de Anthropic, y no está afiliado ni respaldado por OpenAI ni por Anthropic. Claude es una marca de Anthropic, PBC. BatteryHub y QuotaHub son aplicaciones separadas y ninguna depende de la otra. Proyecto hermano: [BatteryHub](https://github.com/fevegit/BatteryHub).

## Descarga e instalación

El instalador nativo y el ZIP portable de QuotaHub 0.44.0 están disponibles en la [release Native Public Preview](https://github.com/fevegit/QuotaHub/releases/tag/v0.44.0). Ambos paquetes incluyen el host/adaptador nativo y el fallback a la bandeja; no son paquetes tray-only.

El instalador es por usuario y no requiere administrador. El instalador y el ejecutable portable no tienen firma Authenticode oficial. Windows puede mostrar su aviso habitual de editor o SmartScreen; no desactives las protecciones de Windows.

## Funciones y privacidad

- Consultas de solo lectura al app-server de Codex instalado localmente: muestra los límites actuales de 5 horas y semanales, porcentajes usados/restantes y horarios de reinicio. No realiza solicitudes de inferencia, reinicio de límites ni cambios de cuenta.
- Claude Pro (opcional): límites de 5 horas y semanales con sus horarios de reinicio, leídos con el comando `/usage` oficial de Claude Code. No realiza solicitudes de modelo ni consume tokens de generación. Consulta [configuración de Claude](#configuración-de-claude).
- En el menú contextual elige **Visualizar Codex** o **Visualizar Claude**. La elección se guarda y cada proveedor conserva su propio historial.
- Historial y gráficas locales, y notificaciones opcionales de cuota baja.
- Grouped presenta ambos contadores juntos; Individual permite guardar un anclaje por contador. El modo y la posición son ajustes independientes.
- Anclajes centrales y laterales en la configuración exacta compatible, con fallback a la bandeja si falla una comprobación de seguridad.
- Preferencias e historial se guardan por separado de BatteryHub en `%LOCALAPPDATA%\QuotaHub`. No hay telemetría.

El app-server de Codex puede contactar servicios de OpenAI para consultar los datos de cuenta; QuotaHub no afirma funcionar sin conexión. Requiere Windows 11 x64 y, para Codex, una instalación de Codex Desktop o CLI con sesión iniciada. Para Claude, consulta la sección siguiente.

## Configuración de Claude

QuotaHub lee el uso de Claude solo a través del binario oficial de Claude Code de tu equipo.

Requisitos:

- El ejecutable nativo oficial de Claude Code, normalmente `%USERPROFILE%\.local\bin\claude.exe`. Para usar otra ubicación, define `QUOTAHUB_CLAUDE_EXE` con su ruta completa. QuotaHub no ejecuta envoltorios `.cmd` de npm.
- Sesión iniciada con una suscripción Claude.ai Pro o Max: ejecuta `claude login` en una terminal. Un token de `claude setup-token` también sirve (QuotaHub lo confirma leyendo cuotas reales). Las API keys y los proveedores que no son Anthropic (Bedrock, Vertex, Foundry, pasarelas) no se utilizan.

Pasos:

1. Inicia sesión en Claude Code como se indica arriba.
2. Abre el menú contextual de QuotaHub y elige **Visualizar Claude**. La primera lectura se hace de inmediato.

Funcionamiento: cada lectura de Claude ejecuta `claude -p "/usage"`, el comando `/usage` local de tu propio Claude Code en modo no interactivo, con hooks, Remote Control y servidores MCP desactivados solo para ese proceso. No realiza ninguna solicitud de modelo, informa de cero tokens y coste cero, y no guarda ninguna sesión. QuotaHub no lee, copia ni almacena credenciales, y nunca llama directamente a los servidores de Anthropic. Solo guarda tu plan y un hash SHA-256 de tu identidad de cuenta (email, organización y plan).

Actualización: Claude se lee cada 5 minutos (Codex conserva el intervalo de actualización que hayas elegido). Al cambiar a Claude o elegir Actualizar, la lectura se hace al momento. Tras errores o límites de uso, los reintentos se espacian hasta 30 minutos. Los valores se mantienen mientras estén vigentes; si son más antiguos que la ventana de actualización, siguen visibles y se marcan como desactualizados.

Límites: todavía no se muestran los límites por modelo. Los horarios de reinicio usan la zona horaria que indica Claude Code, por ejemplo Europe/Madrid, incluido el cambio de horario de verano.

## Compatibilidad

La vista nativa se validó únicamente en Windows 11 Pro x64, compilación 26300.9818, en la barra horizontal principal, con las identidades exactas de Explorer, `taskbar.dll` y símbolos públicos de Windows que valida el host. Las barras verticales/secundarias y otras compilaciones no están soportadas por esta vista previa. La captura muestra un equipo y distribución, no una garantía universal. Consulta [compatibilidad](docs/COMPATIBILITY.md).

## Rendimiento medido

En una muestra inactiva de 30 segundos, el 30 de noviembre de 2026, mientras BatteryHub también se ejecutaba en Windows 11 Pro x64 compilación 26300, la aplicación y el host nativo de QuotaHub sumaron **29,13 MB de working set**. `Get-Process` no registró un delta de CPU en ese intervalo. Es una única muestra breve, no un benchmark ni una garantía; no se midieron escrituras en disco y se excluyen Explorer y otras aplicaciones.

## Actualizaciones

Las actualizaciones remotas siguen desactivadas hasta configurar una clave de publicación; crear este repositorio no las activa. El actualizador valida manifiestos firmados, SHA-256, activación transaccional y recuperación. La revisión de Codex Security está bloqueada antes del modelado de amenazas, así que no es una auditoría completa. No incluyas credenciales, historiales de cuotas ni rutas personales en informes públicos.

## Gratis, comunidad y contribuciones

QuotaHub es gratuito y de código abierto bajo GPL-3.0-or-later. No tiene funciones de pago, suscripciones, anuncios ni donaciones obligatorias. Las donaciones serán voluntarias si se configura una cuenta oficial; actualmente no hay enlace de donación.

Es un proyecto personal con tiempo de mantenimiento limitado. Se aceptan informes de errores, sugerencias y pull requests. Revisaré las contribuciones cuando tenga disponibilidad y antes de fusionarlas. Envíalos mediante las [plantillas de QuotaHub](https://github.com/fevegit/QuotaHub/issues/new/choose). Consulta [CONTRIBUTING.md](CONTRIBUTING.md).

## Créditos y licencia

QuotaHub reutiliza y adapta el renderizado y la integración nativa de BatteryHub de ferloom y sus colaboradores, basados en el BatteryHub original en C++ de krisgfx9 y sus colaboradores. OpenAI Codex ayudó en el desarrollo; las sugerencias se revisaron y adaptaron. Consulta [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) y [LICENSE](LICENSE).

Consulta la [guía de Reset Alerts](docs/RESET-ALERTS.md) para configurar alertas y conocer sus límites.
