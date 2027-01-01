# Reset Alerts relay (optional)

A small Python service that watches public sources for extraordinary Codex and Claude quota resets and publishes them to your own [ntfy](https://ntfy.sh) topics. It runs on a Linux host, so announcements reach your phone while your PC is off. QuotaHub works without it.

It never reads your account: no credentials, tokens or quota history are involved, and no AI API is called.

## Requirements

- Linux with systemd and Python 3.9 or later (standard library only)
- The [ntfy app](https://docs.ntfy.sh/subscribe/phone/) on your phone

## Setup

1. Generate one topic per provider. Run this twice:

   ```sh
   python3 -c "import secrets; print(secrets.token_urlsafe(32))"
   ```

   Topic names are 32–64 characters of `A-Z a-z 0-9 _ -`. On ntfy.sh a topic name is the only protection: anyone who knows it can read and publish. Keep it private.

2. Install the service as root:

   ```sh
   install -d /opt/quotahub-reset
   install -m 644 service.py classifier.py mirror.py sysnote.py /opt/quotahub-reset/
   install -m 600 config.example.json /etc/quotahub-reset.json
   # edit /etc/quotahub-reset.json and set ntfy_topics.openai and ntfy_topics.anthropic
   install -m 644 quotahub-reset.service /etc/systemd/system/
   systemctl daemon-reload
   systemctl enable --now quotahub-reset
   ```

3. Subscribe to both topics in the ntfy app. Allow notifications, and exclude ntfy from battery optimisation if your phone delays delivery.

4. On Windows, save this file anywhere private, then open **Settings → Reset Alerts → Import relay config**. Order matters: Codex first, Claude second.

   ```json
   { "topics": ["<codex topic>", "<claude topic>"] }
   ```

## Configuration

| Key | Meaning |
|---|---|
| `ntfy_server` | Server the service publishes to. The Windows app only reads `https://ntfy.sh`. |
| `ntfy_topics` | `openai` and `anthropic` topic names. |
| `interval_seconds` | Default polling interval. Minimum 60. |
| `timezone` | Optional IANA name used for dates in phone messages. |
| `heartbeat_topic` | Optional topic that receives a liveness message every five minutes. It counts towards ntfy.sh publishing limits. |
| `feeds` | Sources, each with `provider`, `url` and `enabled`. |

## Sources

- Official status feeds: `status.openai.com` and `status.claude.com`.
- Official developer news: `developers.openai.com/rss.xml`.
- Community leads, always labelled as unverified: one OpenAI community thread and the public [sysnote.net](https://sysnote.net) feed.
- A Discourse source for the Codex forum, disabled until you set trusted author IDs.

Classification is conservative. It can miss announcements, and an announcement is not a guarantee that a reset reaches your account.

## Tests and removal

```sh
python3 -m unittest discover
sudo sh rollback.sh   # disables the service, keeps configuration and history
```
