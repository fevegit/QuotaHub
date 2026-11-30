<p align="center"><img src="res/quotahub.png" width="96" alt="Icono de QuotaHub"></p>

<h1 align="center">QuotaHub</h1>

<p align="center"><strong>Your AI limits. At a glance.</strong><br>Tus límites de IA, de un vistazo.<br>Monitor gratuito y de código abierto de cuotas de Codex para Windows.</p>

<p align="center"><a href="README.md">English</a> · GPL-3.0-or-later</p>

<p align="center"><img src="../BatteryHub/res/publication-taskbar-candidates.png" width="520" alt="Captura real de la barra de tareas de Windows 11 con BatteryHub y QuotaHub en ejecución"></p>

## Acerca del proyecto

Uso OpenAI Codex con frecuencia y quería consultar mis límites de uso sin abrir otra ventana. Inspirado por BatteryHub, adapté parte de su renderizado e integración con la barra de tareas para crear un monitor compacto de cuotas. OpenAI Codex se utilizó como asistente de desarrollo.

QuotaHub es un proyecto comunitario independiente. No es un producto oficial de OpenAI ni está afiliado o respaldado por OpenAI. BatteryHub y QuotaHub son aplicaciones separadas y ninguna depende de la otra. Proyecto hermano: [BatteryHub](https://github.com/fevegit/BatteryHub).

## Descarga e instalación

El instalador nativo y el ZIP portable de la versión 0.43.0 están preparados para revisión. La dirección aprobada es [fevegit/QuotaHub](https://github.com/fevegit/QuotaHub); el repositorio todavía no se ha creado, así que no hay URL pública. El primer lanzamiento será Public Preview cuando se revise. Ambos paquetes incluyen el host/adaptador nativo y el fallback a la bandeja; no son paquetes tray-only.

El instalador es por usuario y no requiere administrador. El instalador y el ejecutable portable no tienen firma Authenticode oficial. Windows puede mostrar su aviso habitual de editor o SmartScreen; no desactives las protecciones de Windows.

## Funciones y privacidad

- Consultas de solo lectura al app-server de Codex instalado localmente: muestra los límites actuales de 5 horas y semanales, porcentajes usados/restantes y horarios de reinicio. No realiza solicitudes de inferencia, reinicio de límites ni cambios de cuenta.
- Historial y gráficas locales, y notificaciones opcionales de cuota baja.
- Grouped presenta ambos contadores juntos; Individual permite guardar un anclaje por contador. El modo y la posición son ajustes independientes.
- Anclajes centrales y laterales en la configuración exacta compatible, con fallback a la bandeja si falla una comprobación de seguridad.
- Preferencias e historial se guardan por separado de BatteryHub en `%LOCALAPPDATA%\QuotaHub`. No hay telemetría.

El app-server de Codex puede contactar servicios de OpenAI para consultar los datos de cuenta; QuotaHub no afirma funcionar sin conexión. Requiere Windows 11 x64 y una instalación de Codex Desktop o CLI con sesión iniciada.

## Compatibilidad

La vista nativa se validó únicamente en Windows 11 Pro x64, compilación 26300.9818, en la barra horizontal principal, con las identidades exactas de Explorer, `taskbar.dll` y símbolos públicos de Windows que valida el host. Las barras verticales/secundarias y otras compilaciones no están soportadas por esta vista previa. La captura muestra un equipo y distribución, no una garantía universal. Consulta [compatibilidad](docs/COMPATIBILITY.md).

## Rendimiento medido

En una muestra inactiva de 30 segundos, el 30 de noviembre de 2026, mientras BatteryHub también se ejecutaba en Windows 11 Pro x64 compilación 26300, la aplicación y el host nativo de QuotaHub sumaron **29,13 MB de working set**. `Get-Process` no registró un delta de CPU en ese intervalo. Es una única muestra breve, no un benchmark ni una garantía; no se midieron escrituras en disco y se excluyen Explorer y otras aplicaciones.
## Actualizaciones

Las actualizaciones remotas están desactivadas hasta configurar un repositorio oficial y una clave pública de firma. El actualizador valida manifiestos firmados, SHA-256, activación transaccional y recuperación; todavía no hay repositorio ni clave de publicación configurados. No incluyas credenciales, historiales de cuotas ni rutas personales en informes públicos.

## Gratis, comunidad y contribuciones

QuotaHub es gratuito y de código abierto bajo GPL-3.0-or-later. No tiene funciones de pago, suscripciones, anuncios ni donaciones obligatorias. Las donaciones serán voluntarias si se configura una cuenta oficial; actualmente no hay enlace de donación.

Es un proyecto personal con tiempo de mantenimiento limitado. Se aceptan informes de errores, sugerencias y pull requests. Revisaré las contribuciones cuando tenga disponibilidad y antes de fusionarlas. Envíalos mediante las [plantillas de QuotaHub](https://github.com/fevegit/QuotaHub/issues/new/choose) una vez que el repositorio esté disponible. Consulta [CONTRIBUTING.md](CONTRIBUTING.md).

## Créditos y licencia

QuotaHub reutiliza y adapta el renderizado y la integración nativa de BatteryHub de ferloom y sus colaboradores, basados en el BatteryHub original en C++ de krisgfx9 y sus colaboradores. OpenAI Codex ayudó en el desarrollo; las sugerencias se revisaron y adaptaron. Consulta [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) y [LICENSE](LICENSE).