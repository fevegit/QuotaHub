# Reset Alerts

QuotaHub polls only while it is running. It uses the existing Windows message loop
and short-lived network workers, with a five-minute interval. No additional
Windows service or AI API is required. Native notifications depend on Windows
notification settings. In Settings > Reset Alerts, enable alerts, choose WAV
files per provider, test each notification, or enable one-minute quota reminders.
System sounds are used until a WAV is selected.

## Private relay

The optional relay can run as a systemd service on a Linux host.
Keep its configuration private and import a JSON file with a topics array
in OpenAI, Claude order using the Windows page. The application stores it
under LocalAppData/QuotaHub/reset-alerts.json. Subscribe to each configured
topic in the Android ntfy app and enable notifications and channel sounds.
Samsung battery restrictions can delay delivery.

ntfy.sh topics are capability URLs. Anyone who obtains a topic can read and
publish messages. Random 32-byte tokens reduce guessing, but do not authenticate
the publisher or provide end-to-end encryption. Only public announcement text
belongs on these topics. Use an authenticated self-hosted relay for sensitive
messages. The Windows client accepts only HTTPS ntfy.sh and disables redirects.
No personal quota, account or credential data is sent to the relay.

## Public alternative

Enable Public status feeds to poll the two official status APIs directly from
Windows. No private server or topic is needed. This mode only detects explicit
extraordinary quota resets in incident text. It cannot reliably predict resets.
The first successful poll establishes a baseline. Subsequent IDs are persisted
locally to reduce repeat notifications after restart. ntfy cache retention
limits recovery after a long outage.

## Sources and limitations

- https://status.openai.com/history.rss and https://status.claude.com/history.rss
  describe incidents, which may omit quota announcements.
- https://developers.openai.com/rss.xml provides official developer news.
- https://community.openai.com/c/codex/37.json exposes public Codex topics.
  The service supports a disabled-by-default Discourse source. Enable it only
  after independently verifying author IDs and setting trusted_author_ids in
  the private feed configuration. Only the first post by an allowed ID is
  considered. Forum replies and community rumors are not official evidence.
- Official social accounts, including https://x.com/ClaudeDevs, can announce
  changes. No reliable free unauthenticated feed with verified author identity
  was established. They are not automatically monitored. Public Discord
  messages require authorized access and verification. No existing Discord
  integration was found in this repository or the inspected LXC services.
- https://help.openai.com/en/articles/20001498-how-resets-work-in-codex
  explains reset types. Banked credits and ordinary scheduled resets differ
  from an extraordinary automatic reset. Eligibility can vary by account.

Classification is conservative and can miss announcements or misclassify
ambiguous text. Announced and applied events can generate separate notices.
No AI calls are made. Free public endpoints have availability and rate limits.

## T3 Code

T3 Code documents native usage limits in thread details at
https://github.com/pingdotgg/t3code/blob/main/docs/user/usage.md .
Enable Settings > Appearance > Thread details > Usage limits if supported by
the installed version. No documented external reset-notification hook was
identified. QuotaHub does not modify T3 Code or its files.

## Recovery

Windows executable backups and restaurar.ps1 are under
LocalAppData/QuotaHub/backup-reset-* or backup-performance-*.
Restore the previous binaries using the corresponding script.
For Linux, back up service code and private configuration before upgrading.
Restore those files and restart the systemd unit. Preserve the event database.

## Validation and performance

Windows release build with experimental-xaml passed. Both providers were
simulated through the classifier and real ntfy delivery. Restart recovered both
messages and a second restart retained the same two IDs. Sound output and
Samsung display require physical confirmation. Windows may suppress balloons.

A five-second idle sample of the installed native preview measured 2 processes
and 27.2 MiB working set before, versus 2 processes and 31.2 MiB after.
Both reported 0 ms CPU at the sampling resolution. This short measurement
does not establish gaming performance or network peak usage. No additional
resident process was added.
