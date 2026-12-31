# Reset Alerts

The service reads the official status RSS feeds every five minutes and publishes
recognized extraordinary reset candidates to independently configured ntfy topics.
Status feeds describe incidents and do not guarantee advance quota announcements.
Classification is conservative and may miss announcements. The service does not
infer a reset from ordinary incident resolution.

The relay can run in a Linux container using systemd.
Its configuration is root-readable only at /etc/quotahub-reset.json.
Topics are generated privately. Subscribe to the corresponding topics in ntfy
on Android. Android supports per-priority sounds and instant delivery, subject
to notification and battery settings. See https://docs.ntfy.sh/subscribe/phone/.

For a public installation, copy config.example.json to a private location,
configure ntfy topics and install the systemd unit with matching paths.
The example contains no credentials. Public ntfy topics are bearer-like names
and should be long and unguessable. A self-hosted authenticated server is preferable
for sensitive content. No AI API is called.

Rollback disables the service and preserves its configuration and history.
Use rollback.sh as root on the same host. The Windows installation has not
been replaced. Windows UI integration, sound selection, delivery verification,
and additional announcement sources remain unfinished.
