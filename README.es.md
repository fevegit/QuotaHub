<p align="center"><img src="res/quotahub.png" width="88" alt="Icono de QuotaHub"></p>

<h1 align="center">QuotaHub</h1>

<p align="center">Los límites de uso de Codex y Claude en tu barra de tareas.<br>Nativo, gratuito y de código abierto.</p>

<p align="center"><a href="README.md">English</a> · <a href="https://github.com/fevegit/QuotaHub/releases">Descargar</a> · GPL-3.0-or-later</p>

<p align="center"><img src="docs/media/widget.png" width="232" alt="Widget de QuotaHub en la barra de tareas con un 75 por ciento para Codex y un 31 por ciento para Claude"></p>

## Qué hace

- **Widget en la barra de tareas.** Porcentaje restante o usado de cada proveedor: 5 horas, semanal, el menor o ambos. Horizontal, vertical o con posición independiente.
- **Tarjeta al pasar el ratón.** Los dos proveedores con cuenta atrás de renovación, historial de siete días, reinicios acumulados y estado de los reinicios.
- **Dashboard.** Resumen, historial, estadísticas y exportación a CSV.
- **Reset Alerts.** Avisa de reinicios extraordinarios de cuota y distingue entre *anunciado*, *aplicado públicamente* y *aplicado en tu cuenta*.
- **Notificaciones.** Avisos persistentes de Windows, sonido independiente por proveedor, enrutamiento Windows/móvil por tipo de evento, deduplicación persistente por canal y avisos opcionales en el móvil mediante ntfy.

<p align="center">
  <img src="docs/media/dashboard.png" width="620" alt="Dashboard con una tarjeta por proveedor e historial semanal">
  <img src="docs/media/hover.png" width="240" alt="Tarjeta emergente con los dos proveedores">
</p>

<p align="center"><sub>Superficies nativas actuales de QuotaHub capturadas en el modo preview aislado con datos de ejemplo deterministas; no se muestra información personal.</sub></p>

## Instalación

1. Descarga el instalador o el ZIP portable desde [Releases](https://github.com/fevegit/QuotaHub/releases) y compruébalo con `SHA256SUMS.txt`.
2. Ejecuta el instalador (por usuario, sin permisos de administrador) o extrae el ZIP en una carpeta con escritura y abre `QuotaHub.exe`.

Los binarios no están firmados, así que Windows SmartScreen puede avisarte. No desactives las protecciones de Windows.

### Requisitos

- Windows 11 x64.
- **Codex:** Codex Desktop o CLI con la sesión iniciada.
- **Claude (opcional):** el ejecutable nativo de Claude Code con un plan Pro o Max (`claude login`). Define `QUOTAHUB_CLAUDE_EXE` si no está en `%USERPROFILE%\.local\bin`.

### Compatibilidad del widget

El widget integrado en la barra de tareas es experimental. Solo se acopla a la compilación exacta en la que se ha verificado (Windows 11 **26300.9818**, barra horizontal principal), comprobando Explorer, `taskbar.dll` y el archivo de símbolos de Microsoft correspondiente. La primera vez ofrece descargar ese archivo desde Microsoft. En cualquier otro sistema QuotaHub usa iconos del área de notificación y el resto de funciones no cambia. Detalles en [Compatibilidad](docs/COMPATIBILITY.md).

## Configuración

<img src="docs/media/settings-widget.png" width="620" alt="Ajustes del widget con vista previa en vivo">

Con clic derecho en el widget tienes **Dashboard**, **Actualizar cuotas**, **Reset Alerts**, **Configuración** y **Salir**. Las páginas de ajustes son General, Providers, Widget, Hover, Notifications, Reset Alerts, Appearance, Advanced y About. La interfaz está en inglés y en español.

## Reset Alerts

| Estado | Significado | Origen |
|---|---|---|
| **Anunciado** | Se ha anunciado un reinicio. | Fuentes públicas o tu relay |
| **Aplicado públicamente** | Una fuente indica que ya se ha aplicado. | Fuentes públicas o tu relay |
| **Aplicado en tu cuenta** | Tus propias lecturas de cuota lo muestran. | Comparación local, sin consultas extra |

La detección en la cuenta es estricta a propósito. Exige una recuperación grande (hasta el 90 % o más, con al menos 35 puntos de subida) bastante antes de la renovación prevista, y además que los reinicios acumulados no hayan bajado o que exista un anuncio que coincida. Las renovaciones normales, los créditos canjeados, los cambios de cuenta y las lecturas antiguas o erróneas no se notifican como reinicios extraordinarios. Si las pruebas no bastan, no se afirma nada. La hora mostrada es la de **detección**; la hora en que se aplicó se desconoce.

QuotaHub nunca canjea un crédito de reinicio. Los créditos acumulados se muestran para Codex cuando Codex los informa; Claude figura como no disponible porque el proveedor no expone una fuente fiable.

### Notificaciones y avisos en el móvil

Actívalos en **Settings → Reset Alerts**. Las notificaciones de Windows permanecen hasta que las descartas, según tu configuración de notificaciones y de concentración.

Para el móvil necesitas tus propios topics de ntfy. Trata los nombres de topics de ntfy.sh como privados: quien los conozca puede leer y publicar mensajes. ntfy muestra el icono del proveedor junto al contenido; Android controla el icono principal de la notificación. El [relay](reset-service/README.md) opcional se ejecuta en un equipo Linux y entrega los anuncios públicos aunque tu PC esté apagado. Los reinicios detectados en tu cuenta solo pueden enviarse mientras QuotaHub está en marcha.

## Rendimiento

Comprobación final de 90 segundos en un PC con Windows 11, sumando la aplicación y el host XAML, con el hover cerrado.

| Memoria residente | Memoria privada | CPU | GPU |
|---|---|---|---|
| 30,85 MiB | 8,10 MiB | < 0,01 % | 0 % observado |

Frente a los 29,03 MiB de working set y 6,50 MiB de memoria privada aprobados anteriormente, esta comprobación breve subió 1,82 MiB y 1,60 MiB respectivamente. La CPU y la GPU 3D quedaron por debajo del umbral de medida. Windows puede recortar las páginas residentes; los resultados varían según equipo y sesión. No se instala ningún servicio de Windows adicional.

## Privacidad

- Los datos de cuota salen de las herramientas que ya tienes: el app-server de Codex (solo métodos de cuenta y límites) y el comando `/usage` de Claude Code. No se hacen peticiones de inferencia, no se gastan tokens y QuotaHub no lee ni guarda credenciales.
- Los ajustes y siete días de historial se quedan en `%LOCALAPPDATA%\QuotaHub`. No hay telemetría.
- Accesos a la red propios de QuotaHub: las fuentes de estado y ntfy.sh, solo si las activas, y el servidor de símbolos de Microsoft si aceptas la descarga.
- Si configuras los avisos en el móvil, un reinicio detectado en tu cuenta envía a tu topic de ntfy el proveedor, los porcentajes de antes y después y la hora de detección.

## Compilación

QuotaHub está hecha en Rust nativo, con interfaz Win32 y host C++/XAML opcional para la barra de tareas; no depende de Electron ni WebView. Consulta [Building](docs/BUILDING.md) y [Architecture](docs/ARCHITECTURE.md). Los informes de errores y las pull requests son bienvenidos; ver [Contributing](CONTRIBUTING.md) y [Security](SECURITY.md).

## Créditos y licencia

[GPL-3.0-or-later](LICENSE). QuotaHub adapta código nativo de dibujo y barra de tareas de [BatteryHub](https://github.com/fevegit/BatteryHub), de ferloom y colaboradores, basado en el trabajo original de krisgfx9. Ver [avisos de terceros](THIRD_PARTY_NOTICES.md). Desarrollado con ayuda de IA.

QuotaHub es un proyecto independiente, sin afiliación ni respaldo de OpenAI o Anthropic. Codex, Claude y sus logotipos son marcas de sus propietarios.
